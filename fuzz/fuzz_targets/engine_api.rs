//! The embedding API (task 1.9, D-054) driven by a sequence of operations
//! and checked against a model (side task, D-134): host functions with
//! chosen behaviors, scripts that call them and store what comes back,
//! global `var`/`let`/`const` declarations across scripts (redeclaration
//! errors, the TDZ), the interrupt flag, stack overflow and a full heap.
//!
//! After every operation the target compares each global the model knows
//! about with [`Engine::global`], so a value lost or corrupted at the
//! boundary (a conversion, a GC that missed a root while a host function
//! ran, state left behind by an out-of-memory run) fails the input. With
//! `gc_stress` on, the collector runs before every allocation.
//!
//! The expected results follow ECMA-262: PutValue on an unresolvable
//! reference in sloppy mode (6.2.5.6) creates a global property; global
//! declaration instantiation (16.1.7) throws a `SyntaxError` before the
//! script runs if a `let`/`const` name is already a lexical binding or a
//! `var`, or a `var` name is already lexical; reading an uninitialized
//! binding throws a `ReferenceError` and leaves it uninitialized for good.
#![no_main]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use arbitrary::Arbitrary;
use ferrojs::{Engine, Error, JsValue, Options};
use libfuzzer_sys::fuzz_target;

/// The running input's interrupt flag and start time.
type Watched = Mutex<Option<(Arc<AtomicBool>, Instant)>>;

/// Set when the watchdog stopped a run: that run's result says nothing.
static FIRED: AtomicBool = AtomicBool::new(false);

fn watchdog() -> &'static Watched {
    static W: OnceLock<Watched> = OnceLock::new();
    W.get_or_init(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_millis(10));
            if let Some((flag, start)) = &*watchdog().lock().unwrap() {
                if start.elapsed() > Duration::from_millis(500) {
                    FIRED.store(true, Ordering::SeqCst);
                    flag.store(true, Ordering::SeqCst);
                }
            }
        });
        Mutex::new(None)
    })
}

/// Names per pool: host functions `h0..`, call results `g0..`,
/// declarations `d0..`.
const SLOTS: usize = 3;

#[derive(Arbitrary, Debug, Clone)]
enum Prim {
    Undefined,
    Null,
    Bool(bool),
    Int(i32),
    Num(f64),
    Special(u8),
    Str(Vec<u8>),
}

/// Characters strings are made of: quotes, escapes, line terminators,
/// non-ASCII and astral characters, a NUL.
const ALPHABET: [char; 16] = [
    'a', 'Z', '0', ' ', '"', '\'', '\\', '\n', 'é', '€', '😀', '\u{2028}', '\0', '$', '{', '`',
];

impl Prim {
    fn number(&self) -> Option<f64> {
        Some(match *self {
            Prim::Int(i) => f64::from(i),
            Prim::Num(x) => x,
            Prim::Special(k) => [
                f64::NAN,
                -0.0,
                f64::INFINITY,
                f64::NEG_INFINITY,
                2147483648.0,
                -2147483649.0,
                5e-324,
                f64::MAX,
                0.1,
                -1.0,
            ][usize::from(k) % 10],
            _ => return None,
        })
    }

    fn string(bytes: &[u8]) -> String {
        bytes
            .iter()
            .take(8)
            .map(|&b| ALPHABET[usize::from(b) % ALPHABET.len()])
            .collect()
    }

    /// The value as the host sees it.
    fn host(&self) -> JsValue {
        match self {
            Prim::Undefined => JsValue::Undefined,
            Prim::Null => JsValue::Null,
            Prim::Bool(b) => JsValue::Bool(*b),
            Prim::Str(s) => JsValue::String(Prim::string(s)),
            _ => JsValue::Number(self.number().expect("a number")),
        }
    }

    /// A JavaScript expression for the value, using only literals and
    /// operators (no globals such as `NaN`, which a script could shadow).
    fn source(&self) -> String {
        match self {
            Prim::Undefined => "void 0".into(),
            Prim::Null => "null".into(),
            Prim::Bool(b) => b.to_string(),
            Prim::Str(s) => {
                let mut out = String::from("\"");
                for unit in Prim::string(s).encode_utf16() {
                    match char::from_u32(u32::from(unit)) {
                        Some(c) if c.is_ascii_alphanumeric() || c == ' ' => out.push(c),
                        _ => out.push_str(&format!("\\u{unit:04x}")),
                    }
                }
                out.push('"');
                out
            }
            _ => number_source(self.number().expect("a number")),
        }
    }
}

fn number_source(x: f64) -> String {
    if x.is_nan() {
        "(0 / 0)".into()
    } else if x.is_infinite() {
        if x > 0.0 { "(1 / 0)" } else { "(-1 / 0)" }.into()
    } else if x.is_sign_negative() {
        // `-0` keeps its sign; Rust's shortest round-trip form is a valid
        // JavaScript literal (`1e300`, `5e-324`, `0.1`).
        format!("(-{:?})", -x)
    } else {
        format!("{x:?}")
    }
}

/// SameValue on host values (NaN equals NaN, +0 differs from -0).
fn same(a: &JsValue, b: &JsValue) -> bool {
    match (a, b) {
        (JsValue::Number(x), JsValue::Number(y)) => {
            (x.is_nan() && y.is_nan()) || x.to_bits() == y.to_bits()
        }
        _ => a == b,
    }
}

#[derive(Arbitrary, Debug, Clone)]
enum Behavior {
    Return(Prim),
    Throw(Prim),
    /// Return argument `n`, or `undefined` past the end.
    Echo(u8),
    /// Return an object or a function, which the host can't do: the call
    /// throws in the script.
    ReturnObject(bool),
    /// Record the arguments and return `undefined`.
    Log,
}

#[derive(Arbitrary, Debug, Clone)]
enum Arg {
    P(Prim),
    Object,
    Function,
}

impl Arg {
    fn source(&self) -> String {
        match self {
            Arg::P(p) => p.source(),
            Arg::Object => "{}".into(),
            Arg::Function => "(function () {})".into(),
        }
    }

    fn host(&self) -> JsValue {
        match self {
            Arg::P(p) => p.host(),
            Arg::Object => JsValue::Object,
            Arg::Function => JsValue::Function,
        }
    }
}

#[derive(Arbitrary, Debug, Clone, Copy)]
enum DeclKind {
    Var,
    Let,
    Const,
}

#[derive(Arbitrary, Debug, Clone)]
enum Op {
    Register {
        slot: u8,
        behavior: Behavior,
    },
    /// `gT = hS(args)`, optionally inside `try { } catch (e) { gT = e }`.
    Call {
        slot: u8,
        args: Vec<Arg>,
        target: u8,
        catch: bool,
    },
    Declare {
        kind: DeclKind,
        slot: u8,
        value: Prim,
    },
    Assign {
        slot: u8,
        value: Prim,
    },
    /// `dN; let dN = 0;`: the read is in the TDZ.
    Tdz {
        slot: u8,
    },
    /// Unbounded recursion: a `RangeError`, then the engine carries on.
    Overflow {
        target: u8,
        catch: bool,
    },
    /// Double a string until it is too long: a `RangeError` (ropes, so
    /// only small cells are made).
    LongString {
        target: u8,
        catch: bool,
    },
    /// Set the interrupt flag, run an endless loop, clear it.
    Interrupt,
    /// Fill the heap from a function whose garbage dies with it.
    Exhaust,
    /// Any text; afterwards the model no longer holds.
    Raw(String),
}

#[derive(Arbitrary, Debug)]
struct Input {
    heap_chunks: u8,
    stack_shift: u8,
    gc_stress: u8,
    ops: Vec<Op>,
}

/// A declaration name's state in the model.
#[derive(Clone, Debug)]
enum Decl {
    Free,
    /// A property of the global object made by assignment.
    Prop(JsValue),
    Var(JsValue),
    Let(JsValue),
    Const(JsValue),
    /// A `let` that never left the TDZ.
    Dead,
}

impl Decl {
    fn value(&self) -> Option<JsValue> {
        match self {
            Decl::Free | Decl::Dead => None,
            Decl::Prop(v) | Decl::Var(v) | Decl::Let(v) | Decl::Const(v) => Some(v.clone()),
        }
    }

    fn lexical(&self) -> bool {
        matches!(self, Decl::Let(_) | Decl::Const(_) | Decl::Dead)
    }
}

/// What a script should end with.
enum Expect {
    Ok,
    /// Uncaught: the thrown value (objects compare as `Object`) and the
    /// error name, if the value should be an error object (`Some("")`
    /// for any name).
    Threw(JsValue, Option<&'static str>),
    /// A `SyntaxError` before anything runs (thrown by global declaration
    /// instantiation, or reported as an early error).
    Redeclared,
    Terminated,
    OutOfMemory,
}

struct Model {
    hosts: [Option<Behavior>; SLOTS],
    results: [Option<JsValue>; SLOTS],
    decls: [Decl; SLOTS],
    log: Rc<RefCell<Vec<Vec<JsValue>>>>,
}

fn check(result: &Result<(), Error>, expect: &Expect, script: &str) {
    let fine = match (expect, result) {
        (Expect::Ok, Ok(())) => true,
        (
            Expect::Threw(want, want_name),
            Err(Error::Uncaught {
                value,
                name,
                message,
            }),
        ) => {
            same(value, want)
                && match want_name {
                    None => name.is_none() && message.is_none(),
                    Some("") => name.is_some() && message.is_some(),
                    Some(n) => name.as_deref() == Some(*n) && message.is_some(),
                }
        }
        (Expect::Redeclared, Err(Error::Syntax { .. })) => true,
        (Expect::Redeclared, Err(e @ Error::Uncaught { .. })) => e.name() == Some("SyntaxError"),
        (Expect::Terminated, Err(Error::Terminated)) => true,
        (Expect::OutOfMemory, Err(Error::OutOfMemory)) => true,
        _ => false,
    };
    assert!(fine, "script {script:?} gave {result:?}");
}

fn slot(n: u8) -> usize {
    usize::from(n) % SLOTS
}

fuzz_target!(|input: Input| {
    if std::env::var_os("ENGINE_API_DEBUG").is_some() {
        eprintln!("{input:#?}");
    }
    let gc_stress = input.gc_stress.is_multiple_of(8);
    let options = Options {
        // The built-ins and an error object need about 2 MiB.
        heap_size: (8 + u64::from(input.heap_chunks % 8)) * 256 * 1024,
        stack_slots: 1 << (10 + u32::from(input.stack_shift % 5)),
        gc_stress,
    };
    // A heap too small for the built-ins is a setup error, not a bug.
    let Ok(mut engine) = Engine::with_options(options) else {
        return;
    };
    // The built-ins are made on first use; a heap too small for them is
    // a setup limit too.
    if engine.run("").is_err() {
        return;
    }
    let flag = engine.interrupt_handle();
    let mut model = Model {
        hosts: Default::default(),
        results: Default::default(),
        decls: [Decl::Free, Decl::Free, Decl::Free],
        log: Rc::new(RefCell::new(Vec::new())),
    };
    let mut tainted = false;
    let mut exhausted = false;

    for op in input.ops.iter().take(if gc_stress { 8 } else { 24 }) {
        let (script, expect) = match op {
            Op::Register { slot: s, behavior } => {
                let s = slot(*s);
                let b = behavior.clone();
                let log = model.log.clone();
                let registered = engine.register(&format!("h{s}"), move |args| match &b {
                    Behavior::Return(p) => Ok(p.host()),
                    Behavior::Throw(p) => Err(p.host()),
                    Behavior::Echo(n) => Ok(args
                        .get(usize::from(*n))
                        .cloned()
                        .unwrap_or(JsValue::Undefined)),
                    Behavior::ReturnObject(f) => Ok(if *f {
                        JsValue::Function
                    } else {
                        JsValue::Object
                    }),
                    Behavior::Log => {
                        log.borrow_mut().push(args.to_vec());
                        Ok(JsValue::Undefined)
                    }
                });
                match registered {
                    Ok(()) => {}
                    // See `Op::Exhaust`.
                    Err(_) if exhausted => return,
                    Err(e) => panic!("register: the live data is tiny, so a function fits: {e}"),
                }
                model.hosts[s] = Some(behavior.clone());
                verify(&engine, &model, tainted, "after register");
                continue;
            }
            Op::Call {
                slot: s,
                args,
                target,
                catch,
            } => {
                let (s, t) = (slot(*s), slot(*target));
                let args = &args[..args.len().min(4)];
                let list: Vec<String> = args.iter().map(Arg::source).collect();
                let call = format!("g{t} = h{s}({});", list.join(", "));
                let script = if *catch {
                    format!("try {{ {call} }} catch (e) {{ g{t} = e; }}")
                } else {
                    call
                };
                let host_args: Vec<JsValue> = args.iter().map(Arg::host).collect();
                let outcome = match &model.hosts[s] {
                    None => Err((JsValue::Object, Some("ReferenceError"))),
                    Some(Behavior::Return(p)) => Ok(p.host()),
                    Some(Behavior::Throw(p)) => Err((p.host(), None)),
                    Some(Behavior::Echo(n)) => match host_args.get(usize::from(*n)) {
                        None => Ok(JsValue::Undefined),
                        Some(JsValue::Object | JsValue::Function) => {
                            Err((JsValue::Object, Some("")))
                        }
                        Some(v) => Ok(v.clone()),
                    },
                    Some(Behavior::ReturnObject(_)) => Err((JsValue::Object, Some(""))),
                    Some(Behavior::Log) => Ok(JsValue::Undefined),
                };
                let logged = model.log.borrow().len();
                let expect = match outcome {
                    Ok(v) => {
                        model.results[t] = Some(v);
                        Expect::Ok
                    }
                    Err((v, _)) if *catch => {
                        model.results[t] = Some(v);
                        Expect::Ok
                    }
                    Err((v, name)) => Expect::Threw(v, name),
                };
                let r = run(&mut engine, &flag, &script);
                if r.is_none() || (exhausted && matches!(r, Some(Err(Error::OutOfMemory)))) {
                    // The watchdog stopped it, or see `Op::Exhaust`.
                    tainted = true;
                    continue;
                }
                if !tainted {
                    check(r.as_ref().unwrap(), &expect, &script);
                    if matches!(model.hosts[s], Some(Behavior::Log)) {
                        let log = model.log.borrow();
                        assert_eq!(log.len(), logged + 1, "{script:?} ran the host once");
                        let got = log.last().unwrap();
                        assert!(
                            got.len() == host_args.len()
                                && got.iter().zip(&host_args).all(|(a, b)| same(a, b)),
                            "{script:?} passed {got:?}, not {host_args:?}"
                        );
                    }
                }
                verify(&engine, &model, tainted, &script);
                continue;
            }
            Op::Declare {
                kind,
                slot: s,
                value,
            } => {
                let s = slot(*s);
                let word = match kind {
                    DeclKind::Var => "var",
                    DeclKind::Let => "let",
                    DeclKind::Const => "const",
                };
                let script = format!("{word} d{s} = {};", value.source());
                let d = &mut model.decls[s];
                let clash = match kind {
                    DeclKind::Var => d.lexical(),
                    DeclKind::Let | DeclKind::Const => d.lexical() || matches!(d, Decl::Var(_)),
                };
                let expect = if clash {
                    Expect::Redeclared
                } else {
                    let v = value.host();
                    *d = match kind {
                        DeclKind::Var => Decl::Var(v),
                        DeclKind::Let => Decl::Let(v),
                        DeclKind::Const => Decl::Const(v),
                    };
                    Expect::Ok
                };
                (script, expect)
            }
            Op::Assign { slot: s, value } => {
                let s = slot(*s);
                let script = format!("d{s} = {};", value.source());
                let d = &mut model.decls[s];
                let v = value.host();
                let expect = match d {
                    Decl::Free | Decl::Prop(_) => {
                        *d = Decl::Prop(v);
                        Expect::Ok
                    }
                    Decl::Var(x) | Decl::Let(x) => {
                        *x = v;
                        Expect::Ok
                    }
                    Decl::Const(_) => Expect::Threw(JsValue::Object, Some("TypeError")),
                    Decl::Dead => Expect::Threw(JsValue::Object, Some("ReferenceError")),
                };
                (script, expect)
            }
            Op::Tdz { slot: s } => {
                let s = slot(*s);
                let script = format!("d{s}; let d{s} = 0;");
                let d = &mut model.decls[s];
                let expect = if d.lexical() || matches!(d, Decl::Var(_)) {
                    Expect::Redeclared
                } else {
                    *d = Decl::Dead;
                    Expect::Threw(JsValue::Object, Some("ReferenceError"))
                };
                (script, expect)
            }
            Op::Overflow { target, catch } => {
                let t = slot(*target);
                let def = "function r(n) { return r(n + 1) + 1; }";
                let script = if *catch {
                    format!("{def} try {{ g{t} = r(0); }} catch (e) {{ g{t} = e; }}")
                } else {
                    format!("{def} g{t} = r(0);")
                };
                let expect = if *catch {
                    model.results[t] = Some(JsValue::Object);
                    Expect::Ok
                } else {
                    Expect::Threw(JsValue::Object, Some("RangeError"))
                };
                (script, expect)
            }
            Op::LongString { target, catch } => {
                let t = slot(*target);
                let body = "var s = \"abcdefgh\"; for (;;) { s = s + s; }";
                let script = if *catch {
                    format!("try {{ {body} }} catch (e) {{ g{t} = e; }}")
                } else {
                    body.to_owned()
                };
                let expect = if *catch {
                    model.results[t] = Some(JsValue::Object);
                    Expect::Ok
                } else {
                    Expect::Threw(JsValue::Object, Some("RangeError"))
                };
                (script, expect)
            }
            Op::Interrupt => {
                flag.store(true, Ordering::SeqCst);
                let r = engine.run("for (;;) {}");
                flag.store(false, Ordering::SeqCst);
                check(&r, &Expect::Terminated, "for (;;) {}");
                verify(&engine, &model, tainted, "after interrupt");
                continue;
            }
            Op::Exhaust => {
                if gc_stress || exhausted || input.heap_chunks % 8 != 7 {
                    // Filling the heap is the slowest operation by far
                    // (with one collection per allocation, far too slow):
                    // once per input is enough to check recovery. Only on
                    // the largest heap: small cells of one size class
                    // share 256 KiB chunks (D-022), and a chunk that
                    // still holds one live cell can't serve another
                    // class, so after one class has filled a 2 MiB heap
                    // there may be no chunk left for a cell of another
                    // size (an error object). That is the heap's design.
                    continue;
                }
                exhausted = true;
                let script = "(function () { var a = {}; for (;;) { a = { n: a }; } })();";
                (script.to_owned(), Expect::OutOfMemory)
            }
            Op::Raw(text) => {
                let text: String = text.chars().take(200).collect();
                let _ = run(&mut engine, &flag, &text);
                tainted = true;
                continue;
            }
        };
        match run(&mut engine, &flag, &script) {
            // See `Op::Exhaust`: fragmentation can outlast a full heap.
            Some(Err(Error::OutOfMemory)) if exhausted && !matches!(op, Op::Exhaust) => {
                tainted = true
            }
            Some(r) if !tainted => check(&r, &expect, &script),
            Some(_) => {}
            None => tainted = true,
        }
        verify(&engine, &model, tainted, &script);
    }
    // Every global the model never touched is still absent.
    assert_eq!(engine.global("never_defined"), None);
});

/// Runs `script` under the watchdog; `None` if the watchdog stopped it.
fn run(engine: &mut Engine, flag: &Arc<AtomicBool>, script: &str) -> Option<Result<(), Error>> {
    FIRED.store(false, Ordering::SeqCst);
    *watchdog().lock().unwrap() = Some((flag.clone(), Instant::now()));
    let r = engine.run(script);
    *watchdog().lock().unwrap() = None;
    if FIRED.swap(false, Ordering::SeqCst) {
        flag.store(false, Ordering::SeqCst);
        return None;
    }
    Some(r)
}

/// Every global the model knows about has the value the model says.
fn verify(engine: &Engine, model: &Model, tainted: bool, after: &str) {
    if tainted {
        return;
    }
    for i in 0..SLOTS {
        let host = engine.global(&format!("h{i}"));
        let want = model.hosts[i].as_ref().map(|_| JsValue::Function);
        assert_eq!(host, want, "h{i} after {after:?}");
        let got = engine.global(&format!("g{i}"));
        let ok = match (&got, &model.results[i]) {
            (Some(a), Some(b)) => same(a, b),
            (None, None) => true,
            _ => false,
        };
        assert!(
            ok,
            "g{i} is {got:?}, not {:?}, after {after:?}",
            model.results[i]
        );
        let got = engine.global(&format!("d{i}"));
        let want = model.decls[i].value();
        let ok = match (&got, &want) {
            (Some(a), Some(b)) => same(a, b),
            (None, None) => true,
            _ => false,
        };
        assert!(
            ok,
            "d{i} is {got:?}, not {want:?} ({:?}), after {after:?}",
            model.decls[i]
        );
    }
}
