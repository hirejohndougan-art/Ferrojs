//! Abrupt completions, checked against a model.
//!
//! `gen_script` runs generated scripts three ways and checks that garbage
//! collection never changes what they do, but it has no idea what the
//! right output is. This target generates scripts from a small grammar of
//! control flow only, computes what they must print with a model of the
//! spec's completion records written here in Rust, and fails when the
//! engine prints anything else.
//!
//! The grammar, all inside one function `f` that the script calls:
//!
//! - `print` of a fixed string (each statement prints its own id);
//! - `for (let ...)`, `while` and `do ... while` loops of up to three
//!   iterations (`for ... of` is not on `main` yet; when it is, a loop
//!   over a generator whose `finally` prints would check IteratorClose);
//! - labelled blocks and labelled loops; `break` and `continue`, with and
//!   without a label, to any target in scope;
//! - `switch` with fall-through, on a constant or a loop counter, and
//!   sometimes labelled (`break L` leaves it);
//! - `if` on a loop counter (so a jump happens on some iterations only);
//! - `try` with `catch` (with or without a binding), `finally`, or both;
//!   jumps out of `finally` that replace a pending throw, return or jump;
//! - `return` and `throw` of numbers, and a throw from a called function.
//!
//! The script ends by printing what `f` returned or threw. The model
//! (`Model::stmts`) follows ECMAScript's completion rules: §14.15.3
//! (`try` statement evaluation and `UpdateEmpty`), §14.7.1.1
//! (LoopContinues), §14.13.4 (LabelledEvaluation) and §14.12.4
//! (CaseBlockEvaluation).
//!
//! Every generated script ends after a few hundred steps, so a run the
//! watchdog stops (after 2 s) is a failure too: a jump that loops forever.
//! Scripts whose model output passes the line cap are skipped. Set `CONTROL_UNWIND_DUMP=1` to print each script
//! with the expected and actual output to stderr.
#![no_main]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use ferrojs::{Engine, JsValue, Options};
use libfuzzer_sys::fuzz_target;

/// The running engine's interrupt flag and start time.
type Watched = Mutex<Option<(Arc<AtomicBool>, Instant)>>;

fn watchdog() -> &'static Watched {
    static W: OnceLock<Watched> = OnceLock::new();
    W.get_or_init(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_millis(10));
            if let Some((flag, start)) = &*watchdog().lock().unwrap() {
                if start.elapsed() > Duration::from_millis(2000) {
                    flag.store(true, Ordering::Relaxed);
                }
            }
        });
        Mutex::new(None)
    })
}

/// Lines a run may print before it is left out of the comparison.
const MAX_LINES: usize = 2000;

/// The choices the generator makes: the input's bytes first, then a
/// xorshift generator seeded from the whole input (as in `gen_script`),
/// so short inputs still give full-size scripts and every byte of a
/// longer input steers one choice.
struct Src<'a> {
    data: &'a [u8],
    pos: usize,
    rng: u64,
}

impl<'a> Src<'a> {
    fn new(data: &'a [u8]) -> Src<'a> {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &b in data {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
        Src {
            data,
            pos: 0,
            rng: h | 1,
        }
    }

    fn byte(&mut self) -> u8 {
        if let Some(&b) = self.data.get(self.pos) {
            self.pos += 1;
            return b;
        }
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 32) as u8
    }

    /// A number in `0..n` (`n` at most 256).
    fn below(&mut self, n: usize) -> usize {
        usize::from(self.byte()) % n
    }

    /// True `num` times in `den`.
    fn ratio(&mut self, num: usize, den: usize) -> bool {
        self.below(den) < num
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LoopKind {
    /// `for (let iN = 0; iN < k; iN++)`
    For,
    /// `{ let iN = 0; do { ... } while (++iN < k); }`
    DoWhile,
    /// `{ let iN = -1; while (++iN < k) { ... } }`
    While,
}

#[derive(Debug)]
enum Stmt {
    /// `print("pN")`
    Print(u32),
    /// `break;` / `break L;`
    Break(Option<u32>),
    /// `continue;` / `continue L;`
    Continue(Option<u32>),
    Return(i32),
    Throw(i32),
    /// `T(n);` where `function T(n) { throw n; }`
    ThrowCall(i32),
    /// `if (iN === v) stmt`
    If {
        var: u32,
        value: u32,
        then: Box<Stmt>,
    },
    Loop {
        id: u32,
        kind: LoopKind,
        count: u32,
        labelled: bool,
        body: Vec<Stmt>,
    },
    /// `BN: { ... }`
    Block {
        id: u32,
        body: Vec<Stmt>,
    },
    /// `switch (d) { case 0: ... case 1: ... default: ... }`; `d` is a
    /// loop counter or a constant. Cases are listed in source order.
    Switch {
        /// `LN: switch ...`, which `break LN` leaves.
        label: Option<u32>,
        on: Disc,
        cases: Vec<(Option<u32>, Vec<Stmt>)>,
    },
    Try {
        id: u32,
        body: Vec<Stmt>,
        /// `(has a binding, statements)`
        catch: Option<(bool, Vec<Stmt>)>,
        finally: Option<Vec<Stmt>>,
    },
}

#[derive(Debug, Clone, Copy)]
enum Disc {
    Var(u32),
    Const(u32),
}

/// What is in scope where a statement is generated.
#[derive(Clone, Default)]
struct Scope {
    /// Labels that `break L` may name: (id, is a loop).
    labels: Vec<(u32, bool)>,
    /// An unlabelled `break` has a target (a loop or a switch).
    can_break: bool,
    /// An unlabelled `continue` has a target (a loop, not crossed by a
    /// function boundary; switches don't count).
    can_continue: bool,
    /// Loop counters in scope: (loop id, iteration count).
    vars: Vec<(u32, u32)>,
}

struct Gen<'a> {
    r: Src<'a>,
    next_id: u32,
    /// Statements left to generate.
    budget: u32,
}

impl Gen<'_> {
    fn id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    fn small(&mut self) -> i32 {
        self.r.below(10) as i32
    }

    fn block(&mut self, scope: &Scope, depth: u32) -> Vec<Stmt> {
        let n = 1 + self.r.below(3);
        let mut out = Vec::new();
        for _ in 0..n {
            if self.budget == 0 {
                break;
            }
            out.push(self.stmt(scope, depth));
        }
        out
    }

    /// A statement that ends abruptly, or a print: what may go after `if`.
    /// No `return` at the top level of `f`, where it would end the script
    /// at once (a review found one script in eight printed nothing else).
    fn jump(&mut self, scope: &Scope, depth: u32) -> Stmt {
        let labels = scope.labels.clone();
        match self.r.below(7) {
            0 if scope.can_break => Stmt::Break(None),
            1 if scope.can_continue => Stmt::Continue(None),
            2 if !labels.is_empty() => {
                let (l, _) = labels[self.r.below(labels.len())];
                Stmt::Break(Some(l))
            }
            3 => {
                let loops: Vec<u32> = labels.iter().filter(|l| l.1).map(|l| l.0).collect();
                if loops.is_empty() && depth == 0 {
                    Stmt::Throw(self.small())
                } else if loops.is_empty() {
                    Stmt::Return(self.small())
                } else {
                    Stmt::Continue(Some(loops[self.r.below(loops.len())]))
                }
            }
            4 if depth > 0 => Stmt::Return(self.small()),
            5 => {
                if self.r.ratio(1, 3) {
                    Stmt::ThrowCall(self.small())
                } else {
                    Stmt::Throw(self.small())
                }
            }
            _ => Stmt::Print(self.id()),
        }
    }

    fn stmt(&mut self, scope: &Scope, depth: u32) -> Stmt {
        self.budget = self.budget.saturating_sub(1);
        let leaf = depth >= 5 || self.budget == 0;
        let choice = if leaf {
            self.r.below(4)
        } else {
            self.r.below(11)
        };
        match choice {
            0 | 1 => Stmt::Print(self.id()),
            2 => self.jump(scope, depth),
            3 => {
                if scope.vars.is_empty() {
                    return self.jump(scope, depth);
                }
                let (var, count) = scope.vars[self.r.below(scope.vars.len())];
                let value = self.r.below(count as usize) as u32;
                let then = Box::new(self.jump(scope, depth));
                Stmt::If { var, value, then }
            }
            4 | 5 => {
                let id = self.id();
                let kind = match self.r.below(3) {
                    0 => LoopKind::For,
                    1 => LoopKind::DoWhile,
                    _ => LoopKind::While,
                };
                let count = 1 + self.r.below(3) as u32;
                let labelled = self.r.ratio(1, 2);
                let mut inner = scope.clone();
                inner.can_break = true;
                inner.can_continue = true;
                inner.vars.push((id, count));
                if labelled {
                    inner.labels.push((id, true));
                }
                let body = self.block(&inner, depth + 1);
                Stmt::Loop {
                    id,
                    kind,
                    count,
                    labelled,
                    body,
                }
            }
            6 => {
                let id = self.id();
                let mut inner = scope.clone();
                inner.labels.push((id, false));
                let body = self.block(&inner, depth + 1);
                Stmt::Block { id, body }
            }
            7 => {
                let on = if !scope.vars.is_empty() && self.r.ratio(2, 3) {
                    Disc::Var(scope.vars[self.r.below(scope.vars.len())].0)
                } else {
                    Disc::Const(self.r.below(4) as u32)
                };
                let mut inner = scope.clone();
                inner.can_break = true;
                let label = if self.r.ratio(1, 3) {
                    let id = self.id();
                    inner.labels.push((id, false));
                    Some(id)
                } else {
                    None
                };
                let n = 1 + self.r.below(3);
                let mut cases = Vec::new();
                let mut has_default = false;
                for k in 0..n {
                    let test = if !has_default && self.r.ratio(1, 4) {
                        has_default = true;
                        None
                    } else {
                        Some(k as u32)
                    };
                    let body = if self.r.ratio(1, 4) {
                        Vec::new()
                    } else {
                        self.block(&inner, depth + 1)
                    };
                    cases.push((test, body));
                }
                Stmt::Switch { label, on, cases }
            }
            _ => {
                let id = self.id();
                let body = self.block(scope, depth + 1);
                let (catch, finally) = match self.r.below(3) {
                    0 => (Some(self.catch(scope, depth)), None),
                    1 => (None, Some(self.block(scope, depth + 1))),
                    _ => {
                        let c = self.catch(scope, depth);
                        (Some(c), Some(self.block(scope, depth + 1)))
                    }
                };
                Stmt::Try {
                    id,
                    body,
                    catch,
                    finally,
                }
            }
        }
    }

    fn catch(&mut self, scope: &Scope, depth: u32) -> (bool, Vec<Stmt>) {
        let binding = self.r.ratio(3, 4);
        (binding, self.block(scope, depth + 1))
    }
}

// ---------------------------------------------------------------- source

fn emit_block(out: &mut String, body: &[Stmt], ind: usize) {
    for s in body {
        emit(out, s, ind);
    }
}

fn pad(out: &mut String, ind: usize) {
    for _ in 0..ind {
        out.push_str("  ");
    }
}

fn label(l: Option<u32>) -> String {
    match l {
        Some(l) => format!(" L{l}"),
        None => String::new(),
    }
}

fn emit(out: &mut String, s: &Stmt, ind: usize) {
    pad(out, ind);
    match s {
        Stmt::Print(id) => out.push_str(&format!("print(\"p{id}\");\n")),
        Stmt::Break(l) => out.push_str(&format!("break{};\n", label(*l))),
        Stmt::Continue(l) => out.push_str(&format!("continue{};\n", label(*l))),
        Stmt::Return(n) => out.push_str(&format!("return {n};\n")),
        Stmt::Throw(n) => out.push_str(&format!("throw {n};\n")),
        Stmt::ThrowCall(n) => out.push_str(&format!("T({n});\n")),
        Stmt::If { var, value, then } => {
            out.push_str(&format!("if (i{var} === {value})\n"));
            emit(out, then, ind + 1);
        }
        Stmt::Loop {
            id,
            kind,
            count,
            labelled,
            body,
        } => {
            let lab = if *labelled {
                format!("L{id}: ")
            } else {
                String::new()
            };
            match kind {
                LoopKind::For => {
                    out.push_str(&format!(
                        "{lab}for (let i{id} = 0; i{id} < {count}; i{id}++) {{\n"
                    ));
                }
                LoopKind::DoWhile => {
                    out.push_str(&format!("{{ let i{id} = 0; {lab}do {{\n"));
                }
                LoopKind::While => {
                    out.push_str(&format!(
                        "{{ let i{id} = -1; {lab}while (++i{id} < {count}) {{\n"
                    ));
                }
            }
            pad(out, ind + 1);
            out.push_str(&format!("print(\"l{id}:\" + i{id});\n"));
            emit_block(out, body, ind + 1);
            pad(out, ind);
            match kind {
                LoopKind::DoWhile => out.push_str(&format!("}} while (++i{id} < {count}); }}\n")),
                LoopKind::While => out.push_str("} }\n"),
                LoopKind::For => out.push_str("}\n"),
            }
        }
        Stmt::Block { id, body } => {
            out.push_str(&format!("L{id}: {{\n"));
            emit_block(out, body, ind + 1);
            pad(out, ind);
            out.push_str("}\n");
        }
        Stmt::Switch { label, on, cases } => {
            if let Some(l) = label {
                out.push_str(&format!("L{l}: "));
            }
            match on {
                Disc::Var(v) => out.push_str(&format!("switch (i{v}) {{\n")),
                Disc::Const(c) => out.push_str(&format!("switch ({c}) {{\n")),
            }
            for (l, body) in cases {
                pad(out, ind);
                match l {
                    Some(k) => out.push_str(&format!("case {k}:\n")),
                    None => out.push_str("default:\n"),
                }
                emit_block(out, body, ind + 1);
            }
            pad(out, ind);
            out.push_str("}\n");
        }
        Stmt::Try {
            id,
            body,
            catch,
            finally,
        } => {
            out.push_str("try {\n");
            emit_block(out, body, ind + 1);
            pad(out, ind);
            out.push('}');
            if let Some((binding, cbody)) = catch {
                if *binding {
                    out.push_str(" catch (e) {\n");
                    pad(out, ind + 1);
                    out.push_str(&format!("print(\"c{id}:\" + e);\n"));
                } else {
                    out.push_str(" catch {\n");
                    pad(out, ind + 1);
                    out.push_str(&format!("print(\"c{id}\");\n"));
                }
                emit_block(out, cbody, ind + 1);
                pad(out, ind);
                out.push('}');
            }
            if let Some(fbody) = finally {
                out.push_str(" finally {\n");
                pad(out, ind + 1);
                out.push_str(&format!("print(\"f{id}\");\n"));
                emit_block(out, fbody, ind + 1);
                pad(out, ind);
                out.push('}');
            }
            out.push('\n');
        }
    }
}

const PRELUDE: &str = "\
function T(n) { throw n; }
";

fn source(body: &[Stmt]) -> String {
    let mut out = String::from(PRELUDE);
    out.push_str("function f() {\n");
    emit_block(&mut out, body, 1);
    out.push_str("}\ntry { print(\"r:\" + f()); } catch (e) { print(\"e:\" + e); }\n");
    out
}

// ----------------------------------------------------------------- model

/// A completion record. `Break`/`Continue` carry the label, if any.
#[derive(Debug, Clone, Copy, PartialEq)]
enum C {
    Normal,
    Break(Option<u32>),
    Continue(Option<u32>),
    Return(i32),
    Throw(i32),
}

struct Model {
    out: Vec<String>,
    /// Current value of each loop counter in scope, by loop id.
    vars: Vec<(u32, u32)>,
}

/// The model gave up: the output is past the line cap.
struct Overflow;

impl Model {
    fn print(&mut self, s: String) -> Result<(), Overflow> {
        if self.out.len() >= MAX_LINES {
            return Err(Overflow);
        }
        self.out.push(s);
        Ok(())
    }

    fn var(&self, id: u32) -> u32 {
        self.vars.iter().rev().find(|v| v.0 == id).unwrap().1
    }

    /// A statement list: stops at the first abrupt completion. (Completion
    /// *values* are not observable here, so `UpdateEmpty` doesn't matter.)
    fn stmts(&mut self, body: &[Stmt]) -> Result<C, Overflow> {
        for s in body {
            let c = self.stmt(s)?;
            if c != C::Normal {
                return Ok(c);
            }
        }
        Ok(C::Normal)
    }

    fn stmt(&mut self, s: &Stmt) -> Result<C, Overflow> {
        Ok(match s {
            Stmt::Print(id) => {
                self.print(format!("p{id}"))?;
                C::Normal
            }
            Stmt::Break(l) => C::Break(*l),
            Stmt::Continue(l) => C::Continue(*l),
            Stmt::Return(n) => C::Return(*n),
            Stmt::Throw(n) | Stmt::ThrowCall(n) => C::Throw(*n),
            Stmt::If { var, value, then } => {
                if self.var(*var) == *value {
                    self.stmt(then)?
                } else {
                    C::Normal
                }
            }
            Stmt::Loop {
                id,
                kind: _,
                count,
                labelled,
                body,
            } => {
                let mine = |l: Option<u32>| l.is_none() || (*labelled && l == Some(*id));
                let mut result = C::Normal;
                for i in 0..*count {
                    self.vars.push((*id, i));
                    self.print(format!("l{id}:{i}"))?;
                    let c = self.stmts(body)?;
                    self.vars.pop();
                    // LoopContinues (§14.7.1.1): normal, or a `continue`
                    // aimed at this loop.
                    match c {
                        C::Normal => {}
                        C::Continue(l) if mine(l) => {}
                        C::Break(l) if mine(l) => break,
                        other => {
                            result = other;
                            break;
                        }
                    }
                }
                result
            }
            Stmt::Block { id, body } => match self.stmts(body)? {
                C::Break(Some(l)) if l == *id => C::Normal,
                c => c,
            },
            Stmt::Switch { label, on, cases } => {
                let d = match on {
                    Disc::Var(v) => self.var(*v),
                    Disc::Const(c) => *c,
                };
                // CaseBlockEvaluation: the first matching `case`, else
                // `default`; then fall through to the end.
                let start = cases
                    .iter()
                    .position(|(l, _)| *l == Some(d))
                    .or_else(|| cases.iter().position(|(l, _)| l.is_none()));
                let mut c = C::Normal;
                if let Some(start) = start {
                    for (_, body) in &cases[start..] {
                        c = self.stmts(body)?;
                        if c != C::Normal {
                            break;
                        }
                    }
                }
                // The switch takes an unlabelled `break`; a labelled one
                // that names it is LabelledEvaluation's (§14.13.4).
                match c {
                    C::Break(None) => C::Normal,
                    C::Break(Some(l)) if Some(l) == *label => C::Normal,
                    c => c,
                }
            }
            Stmt::Try {
                id,
                body,
                catch,
                finally,
            } => {
                let mut c = self.stmts(body)?;
                if let (C::Throw(v), Some((binding, cbody))) = (c, catch) {
                    if *binding {
                        self.print(format!("c{id}:{v}"))?;
                    } else {
                        self.print(format!("c{id}"))?;
                    }
                    c = self.stmts(cbody)?;
                }
                if let Some(fbody) = finally {
                    self.print(format!("f{id}"))?;
                    let f = self.stmts(fbody)?;
                    // An abrupt `finally` replaces whatever was pending.
                    if f != C::Normal {
                        c = f;
                    }
                }
                c
            }
        })
    }
}

fn expected(body: &[Stmt]) -> Option<Vec<String>> {
    let mut m = Model {
        out: Vec::new(),
        vars: Vec::new(),
    };
    let c = m.stmts(body).ok()?;
    let last = match c {
        C::Normal => "r:undefined".to_string(),
        C::Return(n) => format!("r:{n}"),
        C::Throw(n) => format!("e:{n}"),
        // The generator never lets a jump leave `f`.
        C::Break(_) | C::Continue(_) => unreachable!("jump out of f: {c:?}"),
    };
    m.print(last).ok()?;
    Some(m.out)
}

// ------------------------------------------------------------------- run

fn run(source: &str) -> Vec<String> {
    let mut engine = Engine::with_options(Options {
        heap_size: 16 * 256 * 1024,
        stack_slots: 1 << 12,
        gc_stress: false,
    })
    .expect("engine");
    let printed = Rc::new(RefCell::new(Vec::new()));
    let sink = printed.clone();
    engine
        .register("print", move |args| {
            let line = match args.first() {
                Some(JsValue::String(s)) => s.clone(),
                other => format!("{other:?}"),
            };
            let mut sink = sink.borrow_mut();
            if sink.len() <= MAX_LINES {
                sink.push(line);
            }
            Ok(JsValue::Undefined)
        })
        .expect("print");
    *watchdog().lock().unwrap() = Some((engine.interrupt_handle(), Instant::now()));
    let result = engine.run(source);
    *watchdog().lock().unwrap() = None;
    // Syntax errors, `Unsupported`, a timeout or a full heap: none can
    // happen to a script of this grammar on a working engine.
    if let Err(e) = result {
        panic!("the script failed: {e:?}\n--- script:\n{source}");
    }
    let lines = printed.borrow().clone();
    lines
}

fuzz_target!(|data: &[u8]| {
    let mut g = Gen {
        r: Src::new(data),
        next_id: 0,
        budget: 30,
    };
    let body = g.block(&Scope::default(), 0);
    let src = source(&body);
    let dump = std::env::var_os("CONTROL_UNWIND_DUMP").is_some();
    let Some(want) = expected(&body) else {
        return;
    };
    let got = run(&src);
    if dump {
        eprintln!("---\n{src}=> want {want:?}\n   got  {got:?}");
    }
    assert_eq!(
        got, want,
        "the engine's output differs from the model's\n--- script:\n{src}"
    );
});
