//! GC stress must not change what a script does (D-016, D-023). The input
//! bytes drive a small generator of allocation-heavy scripts (objects,
//! strings and ropes, closures, constructors, getters, thrown values, all
//! of it only through features `main` already runs). Each script runs
//! twice on fresh engines with a small heap: once normally and once with
//! `gc_stress`, which collects before every allocation. Everything the
//! script prints and how it ended must be identical. A handle the
//! interpreter forgot to root shows up here as a different printout, a
//! wrong identity, a panic or a debug assertion in the collector.
//!
//! Generated loops are bounded, so scripts end; a watchdog still sets the
//! interrupt flag after one second, and a run that ends `Terminated` or
//! `OutOfMemory` is not compared (both depend on timing or on when the
//! collector runs, not on what the script means).
//!
//! `GC_STRESS_FUZZ_SHOW=1` prints each generated script to stderr.
#![no_main]

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use ferrojs::{Engine, Error, JsValue, Options};
use libfuzzer_sys::fuzz_target;

/// The running input's interrupt flag and start time.
type Watched = Mutex<Option<(Arc<AtomicBool>, Instant)>>;

fn watchdog() -> &'static Watched {
    static W: OnceLock<Watched> = OnceLock::new();
    W.get_or_init(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_millis(10));
            if let Some((flag, start)) = &*watchdog().lock().unwrap() {
                if start.elapsed() > Duration::from_secs(1) {
                    flag.store(true, Ordering::Relaxed);
                }
            }
        });
        Mutex::new(None)
    })
}

/// Helpers every generated script can call. `dump` prints a value and the
/// objects it reaches (two levels deep), so a corrupted or freed object
/// changes the output. Nothing here may depend on the heap layout.
const PRELUDE: &str = r#"
function dump(v, d) {
  if (typeof v === "function") return "fn";
  if (typeof v !== "object" || v === null) {
    if (v === 0 && 1 / v < 0) return "number:-0";
    return typeof v + ":" + v;
  }
  if (d > 1) return "obj";
  return "{a=" + dump(v.a, d + 1) + ",b=" + dump(v.b, d + 1) +
    ",p=" + dump(v.p, d + 1) + ",k0=" + dump(v.k0, d + 1) +
    ",k1=" + dump(v.k1, d + 1) + ",k2=" + dump(v.k2, d + 1) +
    ",0=" + dump(v[0], d + 1) + ",1=" + dump(v[1], d + 1) + "}";
}
function isObj(v) { return typeof v === "object" && v !== null; }
function mk(x, y) {
  var s = "c";
  return function (z) { s = s + "!"; return { a: x, b: y, p: s, k0: z }; };
}
function F(x) { this.p = x; this.k1 = "f"; }
function chain(n, tail) {
  var o = tail;
  for (var i = 0; i < n; i++) { o = { a: o, b: "n" + i }; }
  return o;
}
function walk(o) {
  var n = 0;
  while (isObj(o) && n < 20) { o = o.a; n++; }
  return n;
}
var v0 = 0, v1 = "s", v2 = null, v3 = undefined;
"#;

const VARS: usize = 4;
const MAX_STMTS: usize = 48;
const MAX_DEPTH: u32 = 2;

/// Reads the input as a stream of small choices; past the end every choice
/// is 0, which ends the script.
struct Choices<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Choices<'_> {
    fn byte(&mut self) -> u8 {
        let b = self.data.get(self.pos).copied().unwrap_or(0);
        self.pos += 1;
        b
    }
    fn below(&mut self, n: u8) -> u8 {
        self.byte() % n
    }
    fn var(&mut self) -> String {
        format!("v{}", self.below(VARS as u8))
    }
    fn done(&self) -> bool {
        self.pos >= self.data.len()
    }
}

/// A literal: numbers on both sides of the int32/double split, strings,
/// and the other primitives.
fn literal(c: &mut Choices) -> &'static str {
    const LITS: [&str; 12] = [
        "0",
        "-0",
        "1",
        "-1",
        "1.5",
        "2147483647",
        "2147483648",
        "NaN",
        "\"\"",
        "\"x\"",
        "true",
        "null",
    ];
    LITS[usize::from(c.below(LITS.len() as u8))]
}

/// An expression whose evaluation allocates or reads heap values.
fn expr(c: &mut Choices) -> String {
    let (x, y) = (c.var(), c.var());
    match c.below(14) {
        0 => literal(c).to_string(),
        1 => x,
        2 => format!("{x} + {y}"),
        3 => format!("\"s\" + {x} + \"t\" + {y}"),
        4 => format!("{{ a: {x}, b: {y} }}"),
        5 => format!("{{ a: {x}, get b() {{ return {y}; }}, k2: \"g\" }}"),
        6 => format!("(isObj({x}) ? {x}.a : {y})"),
        7 => format!("(isObj({x}) ? {x}.b : {y})"),
        8 => format!("mk({x}, {y})"),
        9 => format!("(typeof {x} === \"function\" ? {x}({y}) : {y})"),
        10 => format!("new F({x})"),
        11 => format!("chain({}, {x})", c.below(6)),
        12 => format!("({x} === {y})"),
        _ => format!("walk({x})"),
    }
}

fn stmt(c: &mut Choices, out: &mut String, depth: u32) {
    let x = c.var();
    let indent = "  ".repeat(depth as usize + 1);
    match c.below(10) {
        0..=3 => {
            let e = expr(c);
            let _ = writeln!(out, "{indent}{x} = {e};");
        }
        4 => {
            let k = c.below(3);
            let e = expr(c);
            let _ = writeln!(out, "{indent}if (isObj({x})) {x}.k{k} = {e};");
        }
        5 => {
            let i = c.below(3);
            let e = expr(c);
            let _ = writeln!(out, "{indent}if (isObj({x})) {x}[{i}] = {e};");
        }
        6 => {
            let k = c.below(3);
            let _ = writeln!(out, "{indent}if (isObj({x})) delete {x}.k{k};");
        }
        7 if depth < MAX_DEPTH => {
            let n = c.below(5);
            let i = format!("i{depth}");
            let _ = writeln!(out, "{indent}for (var {i} = 0; {i} < {n}; {i}++) {{");
            for _ in 0..=c.below(3) {
                stmt(c, out, depth + 1);
            }
            let _ = writeln!(out, "{indent}}}");
        }
        8 if depth < MAX_DEPTH => {
            let thrown = expr(c);
            let _ = writeln!(out, "{indent}try {{");
            stmt(c, out, depth + 1);
            let _ = writeln!(out, "{indent}  throw {thrown};");
            let _ = writeln!(out, "{indent}}} catch (e) {{ {x} = e; }}");
        }
        _ => {
            let _ = writeln!(out, "{indent}print(dump({x}, 0));");
        }
    }
}

/// The script for `data`: the prelude, then each statement in its own
/// `try` (so one TypeError doesn't end the rest), then a dump of every
/// variable.
fn generate(data: &[u8]) -> String {
    let mut c = Choices { data, pos: 0 };
    let mut out = String::from(PRELUDE);
    for _ in 0..MAX_STMTS {
        if c.done() {
            break;
        }
        out.push_str("try {\n");
        stmt(&mut c, &mut out, 0);
        out.push_str("} catch (e) { print(\"caught \" + (isObj(e) ? e.name : dump(e, 0))); }\n");
    }
    for v in 0..VARS {
        let _ = writeln!(out, "print(\"v{v} \" + dump(v{v}, 0));");
    }
    out
}

/// What one run printed and how it ended.
#[derive(Debug, PartialEq)]
enum Outcome {
    Ran(Vec<String>, Result<(), Error>),
    /// Interrupted or out of memory: not comparable.
    Skip,
}

fn run(source: &str, gc_stress: bool) -> Outcome {
    let mut engine = Engine::with_options(Options {
        // 16 chunks: engine setup no longer fits in 8 since the Phase 1
        // built-ins (D-072, D-121).
        heap_size: 16 * 256 * 1024,
        stack_slots: 1 << 14,
        gc_stress,
    })
    .expect("engine");
    let printed = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&printed);
    engine
        .register("print", move |args| {
            let line: Vec<String> = args.iter().map(JsValue::to_string).collect();
            sink.borrow_mut().push(line.join(" "));
            Ok(JsValue::Undefined)
        })
        .expect("print");
    *watchdog().lock().unwrap() = Some((engine.interrupt_handle(), Instant::now()));
    let result = engine.run(source);
    *watchdog().lock().unwrap() = None;
    if matches!(result, Err(Error::Terminated | Error::OutOfMemory)) {
        return Outcome::Skip;
    }
    drop(engine);
    let printed = Rc::try_unwrap(printed)
        .expect("engine dropped")
        .into_inner();
    Outcome::Ran(printed, result)
}

fuzz_target!(|data: &[u8]| {
    let source = generate(data);
    if std::env::var_os("GC_STRESS_FUZZ_SHOW").is_some() {
        eprintln!("{source}");
    }
    let normal = run(&source, false);
    if normal == Outcome::Skip {
        return;
    }
    let stressed = run(&source, true);
    if stressed == Outcome::Skip {
        return;
    }
    if let Outcome::Ran(_, Err(e @ (Error::Syntax { .. } | Error::Unsupported(_)))) = &normal {
        panic!("the generator made a script FerroJS rejects: {e}\n{source}");
    }
    assert_eq!(
        normal, stressed,
        "GC stress changed the script's behavior:\n{source}"
    );
});
