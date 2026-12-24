//! Generated JavaScript through the whole engine, three ways.
//!
//! Random bytes rarely parse, so `run_script` mostly tests the parser's
//! error paths. This target turns the input into a valid script instead,
//! from a small grammar of what the engine supports on `main`: `let`
//! bindings, numbers, strings, booleans, `null`/`undefined`, the binary,
//! logical, conditional and unary operators, `typeof`, objects with
//! property reads, writes, computed keys and `delete`, functions,
//! closures, arrows, `new` and `instanceof`, `if`, bounded `for` and
//! `while` loops with `break`/`continue`, `try`/`catch`/`finally` and
//! `throw` (of plain values and of `Error`/`TypeError` objects). Every
//! statement may `print` a value.
//!
//! The same script then runs on three fresh engines:
//!
//! 1. a large heap (collections are rare);
//! 2. a small heap (collections happen on their own, mid-script);
//! 3. GC stress (a collection before every allocation, which also runs
//!    the heap verifier after each collection).
//!
//! Collecting garbage must never change what a script does, so the
//! printed lines and the outcome (normal end, or the uncaught value with
//! its name and message) must be the same in all three. Runs that end in
//! `Terminated` (a 200 ms watchdog, for scripts whose loops and calls
//! multiply) or `OutOfMemory` are left out of the comparison, since those
//! depend on time and heap size. A verifier failure, a panic, or an
//! internal error (the compiler emitting bytecode its own verifier
//! rejects) fails at once.
//!
//! Set `GEN_SCRIPT_DUMP=1` to print each generated script and its
//! outcomes to stderr.
#![no_main]

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use ferrojs::{Engine, Error, JsValue, Options};
use libfuzzer_sys::fuzz_target;

/// The running engine's interrupt flag and start time.
type Watched = Mutex<Option<(Arc<AtomicBool>, Instant)>>;

fn watchdog() -> &'static Watched {
    static W: OnceLock<Watched> = OnceLock::new();
    W.get_or_init(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_millis(10));
            if let Some((flag, start)) = &*watchdog().lock().unwrap() {
                if start.elapsed() > Duration::from_millis(200) {
                    flag.store(true, Ordering::Relaxed);
                }
            }
        });
        Mutex::new(None)
    })
}

/// Top-level `let` bindings `v0`..`v3` (always declared first).
const VARS: usize = 4;
/// Top-level functions `f0`..`f2`, each with parameters `a` and `b`.
const FUNCS: usize = 3;
/// Property names used in object literals and accesses.
const PROPS: &[&str] = &["p0", "p1", "p2", "length", "x"];
const STRINGS: &[&str] = &[
    "",
    "a",
    "bc",
    "0",
    "1.5",
    "p1",
    "hello world",
    "\u{e9}\u{4e2d}",
];
const NUMBERS: &[&str] = &[
    "0",
    "1",
    "-1",
    "2",
    "7",
    "0.5",
    "-0",
    "1e21",
    "2147483647",
    "-2147483648",
    "4294967296",
    "NaN",
    "Infinity",
    "3.25",
];

/// Generation never fails; `Result` keeps the `?`s short.
type Result<T> = std::result::Result<T, std::convert::Infallible>;

/// The choices the generator makes: the input's bytes first, then a
/// xorshift generator seeded from the whole input. Short inputs (all
/// libFuzzer starts with) still give full-size scripts, while every byte
/// of a longer input steers one choice, so mutations stay local.
struct Src<'a> {
    data: &'a [u8],
    pos: usize,
    rng: u64,
}

impl<'a> Src<'a> {
    fn new(data: &'a [u8]) -> Src<'a> {
        // FNV-1a over the input; never zero, which xorshift can't leave.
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

    /// A number in `lo..=hi` (`hi - lo` below 256).
    fn range<T: TryFrom<usize> + TryInto<usize> + Copy>(&mut self, lo: T, hi: T) -> T {
        let (Ok(l), Ok(h)) = (lo.try_into(), hi.try_into()) else {
            unreachable!()
        };
        let n = l + usize::from(self.byte()) % (h - l + 1);
        T::try_from(n).ok().unwrap()
    }

    /// True `num` times in `den`.
    fn ratio(&mut self, num: u8, den: u8) -> bool {
        self.byte() % den < num
    }
}

/// Around a top-level statement: a throw is printed, not fatal.
const CATCH_OPEN: &str = "try { ";
const CATCH_CLOSE: &str =
    "} catch (e) { print('threw', typeof e, e instanceof Error ? e.message : e); }\n";

/// Where the generator is, so it only emits what is valid there.
#[derive(Clone, Copy, Default)]
struct Scope {
    /// Inside a non-arrow function: `return`, `this`, `a`, `b` are valid.
    in_function: bool,
    /// Inside a loop: `break` and `continue` are valid.
    in_loop: bool,
    /// Number of `i<n>` loop counters in scope.
    loop_vars: u32,
    /// Remaining nesting budget.
    depth: u32,
}

struct Gen<'a> {
    r: Src<'a>,
    out: String,
    /// Statements left to emit, so the script stays small.
    budget: u32,
    /// Fresh-name counter for loop counters.
    next_loop: u32,
}

impl Gen<'_> {
    fn pick<T: Copy>(&mut self, items: &[T]) -> Result<T> {
        Ok(items[self.r.range(0, items.len() - 1)])
    }

    fn expr(&mut self, s: Scope) -> Result<()> {
        if s.depth == 0 {
            return self.atom(s);
        }
        let inner = Scope {
            depth: s.depth - 1,
            ..s
        };
        match self.r.range(0, 17) {
            0..=3 => self.atom(s)?,
            4 | 5 => {
                let op = self.pick(&[
                    "+", "+", "-", "*", "/", "%", "<", ">=", "===", "!==", "==", "!=", "&", "|",
                    "^", "<<", ">>", ">>>", "&&", "||", "??", "**",
                ])?;
                self.out.push('(');
                self.expr(inner)?;
                let _ = write!(self.out, " {op} ");
                self.expr(inner)?;
                self.out.push(')');
            }
            6 => {
                let op = self.pick(&["-", "!", "~", "typeof ", "void ", "+"])?;
                let _ = write!(self.out, "({op}");
                self.expr(inner)?;
                self.out.push(')');
            }
            7 => {
                self.out.push('(');
                self.expr(inner)?;
                self.out.push_str(" ? ");
                self.expr(inner)?;
                self.out.push_str(" : ");
                self.expr(inner)?;
                self.out.push(')');
            }
            8 => {
                // An object literal.
                self.out.push('{');
                let n = self.r.range(0, 3);
                for k in 0..n {
                    if k > 0 {
                        self.out.push_str(", ");
                    }
                    if self.r.ratio(1, 6) {
                        self.out.push('[');
                        self.expr(inner)?;
                        self.out.push(']');
                    } else {
                        let p = self.pick(PROPS)?;
                        self.out.push_str(p);
                    }
                    self.out.push_str(": ");
                    self.expr(inner)?;
                }
                self.out.push('}');
            }
            9 => {
                // A property read.
                self.out.push('(');
                self.expr(inner)?;
                self.out.push(')');
                self.member(inner)?;
            }
            10 => {
                // A call of a declared function.
                let f = self.r.range(0, FUNCS - 1);
                let _ = write!(self.out, "f{f}(");
                self.args(inner)?;
                self.out.push(')');
            }
            11 => {
                // A function expression or arrow, maybe called at once.
                let call = self.r.ratio(1, 2);
                if call {
                    self.out.push('(');
                }
                if self.r.ratio(1, 2) {
                    // The body in parentheses, so `{` starts an object.
                    self.out.push_str("((a, b) => (");
                    self.expr(Scope {
                        in_function: false,
                        ..inner
                    })?;
                    self.out.push_str("))");
                } else {
                    self.out.push_str("(function (a, b) { ");
                    self.body(Scope {
                        in_function: true,
                        in_loop: false,
                        ..inner
                    })?;
                    self.out.push_str(" })");
                }
                if call {
                    self.out.push_str(")(");
                    self.args(inner)?;
                    self.out.push(')');
                }
            }
            12 => {
                // Call whatever a binding holds (often not a function).
                let v = self.r.range(0, VARS - 1);
                let _ = write!(self.out, "(typeof v{v} === 'function' ? v{v}(");
                self.args(inner)?;
                let _ = write!(self.out, ") : v{v})");
            }
            13 => {
                let f = self.r.range(0, FUNCS - 1);
                let _ = write!(self.out, "new f{f}(");
                self.args(inner)?;
                self.out.push(')');
            }
            14 => {
                self.out.push('(');
                self.expr(inner)?;
                let f = self.r.range(0, FUNCS - 1);
                let _ = write!(self.out, " instanceof f{f})");
            }
            15 => {
                // Assignment as an expression.
                self.out.push('(');
                self.target(inner)?;
                let op = self.pick(&["=", "=", "+=", "-=", "*=", "|=", "&&=", "||=", "??="])?;
                let _ = write!(self.out, " {op} ");
                self.expr(inner)?;
                self.out.push(')');
            }
            16 => {
                let v = self.r.range(0, VARS - 1);
                let op = self.pick(&["++", "--"])?;
                if self.r.ratio(1, 2) {
                    let _ = write!(self.out, "({op}v{v})");
                } else {
                    let _ = write!(self.out, "(v{v}{op})");
                }
            }
            _ => {
                self.out.push('(');
                self.expr(inner)?;
                self.out.push_str(", ");
                self.expr(inner)?;
                self.out.push(')');
            }
        }
        Ok(())
    }

    fn atom(&mut self, s: Scope) -> Result<()> {
        match self.r.range(0, 9) {
            0 | 1 => {
                let n = self.pick(NUMBERS)?;
                let _ = write!(self.out, "({n})");
            }
            2 | 3 => {
                let st = self.pick(STRINGS)?;
                let _ = write!(self.out, "{st:?}");
            }
            4 => {
                let a = self.pick(&["true", "false", "null", "undefined"])?;
                self.out.push_str(a);
            }
            5 if s.in_function => {
                let a = self.pick(&["a", "b", "this"])?;
                self.out.push_str(a);
            }
            6 if s.loop_vars > 0 => {
                let i = self.r.range(0, s.loop_vars - 1);
                let _ = write!(self.out, "i{i}");
            }
            7 => {
                let f = self.r.range(0, FUNCS - 1);
                let _ = write!(self.out, "f{f}");
            }
            _ => {
                let v = self.r.range(0, VARS - 1);
                let _ = write!(self.out, "v{v}");
            }
        }
        Ok(())
    }

    /// `.p` or `[expr]` after an expression.
    fn member(&mut self, s: Scope) -> Result<()> {
        if self.r.ratio(1, 4) {
            self.out.push('[');
            self.expr(s)?;
            self.out.push(']');
        } else {
            let p = self.pick(PROPS)?;
            let _ = write!(self.out, ".{p}");
        }
        Ok(())
    }

    fn args(&mut self, s: Scope) -> Result<()> {
        let n = self.r.range(0, 3);
        for k in 0..n {
            if k > 0 {
                self.out.push_str(", ");
            }
            self.expr(s)?;
        }
        Ok(())
    }

    /// An assignment target: a binding or a property.
    fn target(&mut self, s: Scope) -> Result<()> {
        match self.r.range(0, 3) {
            0 | 1 => {
                let v = self.r.range(0, VARS - 1);
                let _ = write!(self.out, "v{v}");
            }
            2 if s.in_function => {
                let a = self.pick(&["a", "b"])?;
                self.out.push_str(a);
            }
            _ => {
                let v = self.r.range(0, VARS - 1);
                let _ = write!(self.out, "v{v}");
                self.member(s)?;
            }
        }
        Ok(())
    }

    fn body(&mut self, s: Scope) -> Result<()> {
        let n = self.r.range(0, 4);
        for _ in 0..n {
            self.stmt(s)?;
        }
        if s.in_function && self.r.ratio(2, 3) {
            self.out.push_str("return ");
            self.expr(s)?;
            self.out.push_str("; ");
        }
        Ok(())
    }

    fn block(&mut self, s: Scope) -> Result<()> {
        self.out.push_str("{ ");
        let n = self.r.range(0, 3);
        for _ in 0..n {
            self.stmt(s)?;
        }
        self.out.push_str("} ");
        Ok(())
    }

    fn stmt(&mut self, s: Scope) -> Result<()> {
        if self.budget == 0 {
            return Ok(());
        }
        self.budget -= 1;
        let nested = s.depth > 0;
        let inner = Scope {
            depth: s.depth.saturating_sub(1),
            ..s
        };
        match self.r.range(0, 13) {
            0..=2 => {
                self.out.push_str("print(");
                self.expr(inner)?;
                self.out.push_str("); ");
            }
            3 | 4 => {
                self.target(inner)?;
                let op = self.pick(&["=", "=", "+=", "-="])?;
                let _ = write!(self.out, " {op} ");
                self.expr(inner)?;
                self.out.push_str("; ");
            }
            5 if nested => {
                self.out.push_str("if (");
                self.expr(inner)?;
                self.out.push_str(") ");
                self.block(inner)?;
                if self.r.ratio(1, 2) {
                    self.out.push_str("else ");
                    self.block(inner)?;
                }
            }
            6 if nested => {
                // A bounded counting loop.
                let i = s.loop_vars;
                let n = self.r.range(0, 4);
                let _ = write!(self.out, "for (let i{i} = 0; i{i} < {n}; i{i}++) ");
                self.next_loop += 1;
                self.block(Scope {
                    in_loop: true,
                    loop_vars: s.loop_vars + 1,
                    ..inner
                })?;
            }
            7 if nested => {
                // A bounded `while`, counting down a fresh binding that
                // the body can't name.
                let w = self.next_loop;
                self.next_loop += 1;
                let n = self.r.range(0, 4);
                let _ = write!(self.out, "{{ let w{w} = {n}; while (w{w}-- > 0) ");
                self.block(Scope {
                    in_loop: true,
                    ..inner
                })?;
                self.out.push_str("} ");
            }
            8 if s.in_loop => {
                let kw = self.pick(&["break", "continue"])?;
                self.out.push_str("if (");
                self.expr(inner)?;
                let _ = write!(self.out, ") {kw}; ");
            }
            9 if nested => {
                self.out.push_str("try ");
                self.block(inner)?;
                let finally = self.r.ratio(1, 3);
                if !finally || self.r.ratio(1, 2) {
                    self.out.push_str("catch (e) { print('caught', typeof e); ");
                    if self.r.ratio(1, 2) {
                        self.out
                            .push_str("print(e instanceof Error ? e.message : e); ");
                    }
                    self.out.push_str("} ");
                }
                if finally {
                    self.out.push_str("finally ");
                    self.block(inner)?;
                }
            }
            // Rarer than the others: an uncaught throw ends the script.
            10 if s.in_function || self.r.ratio(1, 3) => {
                self.out.push_str("if (");
                self.expr(inner)?;
                self.out.push_str(") throw ");
                match self.r.range(0, 2) {
                    0 => self.out.push_str("new Error("),
                    1 => self.out.push_str("new TypeError("),
                    _ => self.out.push('('),
                }
                self.expr(inner)?;
                self.out.push_str("); ");
            }
            11 if s.in_function => {
                self.out.push_str("if (");
                self.expr(inner)?;
                self.out.push_str(") return ");
                self.expr(inner)?;
                self.out.push_str("; ");
            }
            12 => {
                let v = self.r.range(0, VARS - 1);
                let _ = write!(self.out, "delete v{v}");
                self.member(inner)?;
                self.out.push_str("; ");
            }
            _ => {
                // Parenthesized, so `{` and `function` start expressions.
                self.out.push('(');
                self.expr(inner)?;
                self.out.push_str("); ");
            }
        }
        Ok(())
    }

    fn script(&mut self) -> Result<()> {
        // Functions first (hoisted anyway), then the bindings, so every
        // name the grammar uses exists.
        for f in 0..FUNCS {
            let _ = write!(self.out, "function f{f}(a, b) {{ ");
            self.body(Scope {
                in_function: true,
                depth: 3,
                ..Scope::default()
            })?;
            self.out.push_str("}\n");
        }
        // Declared before anything runs, so no access is in the TDZ.
        self.out.push_str("let v0, v1, v2, v3;\n");
        for v in 0..VARS {
            self.out.push_str(CATCH_OPEN);
            let _ = write!(self.out, "v{v} = ");
            self.expr(Scope {
                depth: 2,
                ..Scope::default()
            })?;
            self.out.push_str("; ");
            self.out.push_str(CATCH_CLOSE);
        }
        while self.budget > 0 {
            // Most top-level statements catch what they throw, so one
            // throw doesn't end the script; the rest let it escape.
            let guarded = !self.r.ratio(1, 8);
            if guarded {
                self.out.push_str(CATCH_OPEN);
            }
            self.stmt(Scope {
                depth: 3,
                ..Scope::default()
            })?;
            if guarded {
                self.out.push_str(CATCH_CLOSE);
            } else {
                self.out.push('\n');
            }
        }
        Ok(())
    }
}

/// What one run did, in a form that compares exactly (NaN included).
#[derive(Debug, PartialEq)]
enum Run {
    Done {
        printed: Vec<String>,
        end: String,
    },
    /// Timing- or size-dependent: not compared.
    Skip(&'static str),
}

fn run(source: &str, heap_chunks: u64, gc_stress: bool) -> Run {
    let mut engine = Engine::with_options(Options {
        heap_size: heap_chunks * 256 * 1024,
        stack_slots: 1 << 12,
        gc_stress,
    })
    .expect("engine");
    let printed = Rc::new(RefCell::new(Vec::new()));
    let sink = printed.clone();
    engine
        .register("print", move |args| {
            let line: Vec<String> = args.iter().map(show).collect();
            let mut sink = sink.borrow_mut();
            // Bound the output a runaway loop can build.
            if sink.len() < 2000 {
                sink.push(line.join(" "));
            }
            Ok(JsValue::Undefined)
        })
        .expect("print");
    *watchdog().lock().unwrap() = Some((engine.interrupt_handle(), Instant::now()));
    let result = engine.run(source);
    *watchdog().lock().unwrap() = None;
    let end = match result {
        Ok(()) => "ok".to_string(),
        Err(Error::Terminated) => return Run::Skip("terminated"),
        Err(Error::OutOfMemory) => return Run::Skip("out of memory"),
        Err(Error::Unsupported(what)) => {
            assert!(
                !what.starts_with("internal error"),
                "compiler output failed verification: {what}\n{source}"
            );
            return Run::Skip("unsupported");
        }
        Err(Error::Syntax { message, .. }) => {
            // The grammar can produce early errors (e.g. `delete` of a
            // parenthesized binding is fine, but a few operator mixes
            // like `a ?? b || c` are not); they don't depend on the heap.
            format!("syntax: {message}")
        }
        Err(Error::Uncaught {
            value,
            name,
            message,
        }) => format!("uncaught {} {name:?} {message:?}", show(&value)),
    };
    let printed = printed.borrow().clone();
    Run::Done { printed, end }
}

/// A value as text that compares exactly: numbers by their bits, so NaN
/// equals NaN and -0 differs from 0.
fn show(v: &JsValue) -> String {
    match v {
        JsValue::Number(n) => format!("{n}#{:x}", n.to_bits()),
        other => format!("{other:?}"),
    }
}

fuzz_target!(|data: &[u8]| {
    let mut g = Gen {
        r: Src::new(data),
        out: String::new(),
        budget: 40,
        next_loop: 0,
    };
    let _ = g.script();
    let source = g.out;
    let dump = std::env::var_os("GEN_SCRIPT_DUMP").is_some();
    let big = run(&source, 32, false);
    if let Run::Skip(_) = big {
        if dump {
            eprintln!("---\n{source}=> {big:?}");
        }
        return;
    }
    // 16 chunks: engine setup no longer fits in 8 since the Phase 1
    // built-ins (D-072, D-121).
    let small = run(&source, 16, false);
    let stress = run(&source, 32, true);
    if dump {
        eprintln!("---\n{source}=> {big:?}\n   small {small:?}\n   stress {stress:?}");
    }
    for (label, other) in [("small heap", &small), ("GC stress", &stress)] {
        if let Run::Done { .. } = other {
            assert_eq!(
                &big, other,
                "the {label} run differs from the large-heap run\n--- script:\n{source}"
            );
        }
    }
});
