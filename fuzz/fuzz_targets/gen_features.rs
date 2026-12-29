//! Generated Phase 1 JavaScript through the whole engine, three ways.
//!
//! `gen_script` generates the language `main` had before Phase 1 (let
//! bindings, operators, plain objects, functions, loops, `try`). This
//! target generates scripts that lean on what Phase 1 added on top:
//! array literals with holes and spread, the `Array`, `String`, `Object`,
//! `Math`, `JSON` and `Symbol` built-ins, `call`/`apply`/`bind`, rest and
//! default parameters, `arguments`, array and object destructuring (with
//! defaults, nesting and rest), template literals, classes (fields,
//! methods, getters and setters, statics, computed symbol keys, `extends`
//! and `super`), generators (`yield`, `yield*`, spread, `next`, `return`
//! and `throw` on the iterator, `finally` on early exit), the iterator
//! protocol by hand, labelled loops, `switch`, symbols as property keys,
//! async functions with `await`, and promise reactions, all in strict
//! mode.
//!
//! What `main` can't compile yet is left out, so scripts don't end as
//! `Unsupported`: `for-of`, `for-in`, optional chaining, tagged templates,
//! spread in object literals, function declarations in blocks, private
//! class members and accessors on array-index keys, and built-ins that
//! still fail cleanly as unfinished (`builtins/unfinished.rs`: `flat`,
//! `copyWithin`, `replace`, `localeCompare`, `normalize`, the global
//! `Function`). Strings go through the prelude's `iter` (a spread into an
//! array) wherever an iterator is taken, since `String.prototype
//! [@@iterator]` is unfinished too. Add them here as they land.
//!
//! Each script runs on three fresh engines, as in `gen_script`: a large
//! heap, a small heap (collections happen on their own) and GC stress (a
//! collection before every allocation, with the heap verifier). Collecting
//! garbage must never change what a script does, so the printed lines and
//! the outcome must match. Runs that end in `Terminated` (a 200 ms
//! watchdog) or `OutOfMemory` are not compared. A panic, a verifier
//! failure or bytecode the compiler's own verifier rejects fails at once.
//!
//! Every `print` gets one string made by the script's `sh` helper, which
//! formats values the same way on any engine (`-0`, symbols, functions by
//! name, objects as JSON, errors by name only), so the generated scripts
//! are also valid `tests/diff` files. Set `GEN_FEATURES_DUMP=1` to print
//! each script and its outcomes to stderr, or `GEN_FEATURES_DIR=<dir>` to
//! write each script there as `<hash>.js` for a `ferrojs-diff` run against
//! Node (see `docs/held/side-gen-features.md`).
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

/// Top-level `let` bindings `v0`..`v3`.
const VARS: usize = 4;
/// Property names used in literals, accesses and destructuring.
const PROPS: &[&str] = &["p0", "p1", "x", "length", "0"];
const STRINGS: &[&str] = &[
    "",
    "a",
    "bc",
    "0",
    "1.5",
    "p1",
    "x y",
    "\u{e9}\u{4e2d}",
    "\u{1f600}",
];
const NUMBERS: &[&str] = &[
    "0",
    "1",
    "-1",
    "2",
    "3",
    "0.5",
    "-0",
    "1e21",
    "2147483647",
    "4294967295",
    "NaN",
    "Infinity",
];

/// The fixed part of every script: the printing helper and the classes,
/// generators and functions the grammar refers to by name.
const PRELUDE: &str = r#""use strict";
function sh(x) {
  try {
    if (typeof x === 'number') return Object.is(x, -0) ? '-0' : String(x);
    if (typeof x === 'symbol') return 'sym(' + String(x.description) + ')';
    if (typeof x === 'function') return 'fn ' + x.name;
    if (x instanceof Error) return 'err ' + x.name;
    if (typeof x === 'object' && x !== null) {
      return (Array.isArray(x) ? 'arr ' : 'obj ') + JSON.stringify(x);
    }
    return typeof x + ' ' + String(x);
  } catch (e) {
    return 'unshowable ' + (e instanceof Error ? e.name : typeof e);
  }
}
function out(label, x) { print(label + ': ' + sh(x)); }
function iter(x) { return typeof x === 'string' ? [...x] : x; }
const s0 = Symbol('s0');
const s1 = Symbol();
class C0 {
  p0 = 1;
  static count = 0;
  constructor(a, b = 'dflt') { this.x = a; this.p1 = b; C0.count++; }
  m(...r) { return [this.x, r.length, this.p0]; }
  get g() { return this.p1; }
  set g(v) { this.p1 = v; }
  static s(n) { return n === undefined ? C0.count : n; }
  [s0]() { return 'sym method'; }
}
class C1 extends C0 {
  constructor(a, ...rest) { super(a, rest[0]); this.z = rest; }
  m(...r) { return super.m(...r).concat(['C1']); }
  get g() { return 'C1:' + super.g; }
  static s(n) { return 'C1 ' + super.s(n); }
}
function* g0(n, k = 0) {
  try {
    for (let i = 0; i < n && i < 6; i++) { const got = yield i + k; if (got !== undefined) k = got; }
  } finally {
    print('g0 done');
  }
  return 'ret';
}
function* g1(it) { const r = yield* it; yield 'after ' + sh(r); }
function f0(a, b = a, ...c) { return [a, b, c.length, arguments.length]; }
function f1() { return this === undefined ? 'no this' : sh(this); }
async function a0(x) { const y = await x; return [y, await 'second']; }
"#;

/// Generation never fails; `Result` keeps the `?`s short.
type Result<T> = std::result::Result<T, std::convert::Infallible>;

/// The choices the generator makes: the input's bytes first, then a
/// xorshift generator seeded from the whole input (as in `gen_script`).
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

    fn hash(&self) -> u64 {
        self.rng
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
    fn ratio(&mut self, num: u8, den: u8) -> bool {
        self.byte() % den < num
    }
}

/// Around a top-level statement: a throw is printed (by name), not fatal.
const CATCH_OPEN: &str = "try { ";
const CATCH_CLOSE: &str = "} catch (e) { out('threw', e); }\n";

/// Where the generator is, so it only emits what is valid there.
#[derive(Clone, Copy, Default)]
struct Scope {
    /// Inside a non-arrow function: `return`, `arguments`, `a`, `b`.
    in_function: bool,
    /// Inside a generator function: `yield`.
    in_generator: bool,
    /// Inside an async function: `await`.
    in_async: bool,
    /// Inside a loop: `break` and `continue`.
    in_loop: bool,
    /// Number of `i<n>` loop bindings in scope.
    loop_vars: u32,
    /// Remaining nesting budget.
    depth: u32,
}

/// The scope inside an arrow: `yield` and `await` are not valid there.
fn plain(s: Scope) -> Scope {
    Scope {
        in_generator: false,
        in_async: false,
        ..s
    }
}

struct Gen<'a> {
    r: Src<'a>,
    out: String,
    /// Statements left to emit, so the script stays small.
    budget: u32,
    /// Fresh-name counter (loop bindings, labels, destructuring names).
    fresh: u32,
}

impl Gen<'_> {
    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.r.below(items.len())]
    }

    fn push(&mut self, s: &str) {
        self.out.push_str(s);
    }

    fn fresh(&mut self) -> u32 {
        self.fresh += 1;
        self.fresh
    }

    fn expr(&mut self, s: Scope) -> Result<()> {
        if s.depth == 0 {
            return self.atom(s);
        }
        let i = Scope {
            depth: s.depth - 1,
            ..s
        };
        match self.r.below(30) {
            0..=3 => self.atom(s)?,
            4 => {
                let op = self.pick(&[
                    "+", "-", "*", "%", "<", "===", "==", "&", "|", ">>>", "&&", "||", "??", "**",
                    "in",
                ]);
                // `in` needs an object on the right; let it throw otherwise.
                self.push("(");
                self.expr(i)?;
                let _ = write!(self.out, " {op} ");
                self.expr(i)?;
                self.push(")");
            }
            5 => self.array(i)?,
            6 => self.object(i)?,
            7 => {
                // A template literal (tagged templates aren't on main yet).
                self.push("`a");
                let n = self.r.below(3);
                for _ in 0..n {
                    self.push("${");
                    self.expr(i)?;
                    let lit = self.pick(&["", "-", "\\n", "\u{e9}", "\\u0041"]);
                    let _ = write!(self.out, "}}{lit}");
                }
                self.push("`");
            }
            8 => self.array_method(i)?,
            9 => self.string_method(i)?,
            10 => {
                let m = self.pick(&[
                    "Object.keys(",
                    "Object.values(",
                    "Object.entries(",
                    "Object.getOwnPropertyNames(",
                    "Object.freeze(",
                    "Object.isFrozen(",
                    "Object.getPrototypeOf(",
                    "Array.isArray(",
                    "Array.of(",
                    "JSON.stringify(",
                    "String(",
                    "Number(",
                    "Boolean(",
                    "Symbol.keyFor(",
                    "Object.getOwnPropertySymbols(",
                ]);
                self.push(m);
                self.expr(i)?;
                self.push(")");
            }
            11 => {
                let m = self.pick(&[
                    "Math.max",
                    "Math.min",
                    "Math.floor",
                    "Math.abs",
                    "Math.sign",
                    "Math.trunc",
                    "Math.hypot",
                    "Math.round",
                    "Math.sqrt",
                    "Math.atan2",
                    "Math.clz32",
                    "Math.imul",
                ]);
                let _ = write!(self.out, "{m}(");
                self.args(i)?;
                self.push(")");
            }
            12 => {
                // `Object.assign` and spread copy own enumerable keys.
                if self.r.ratio(1, 2) {
                    self.push("Object.assign({}, ");
                    self.expr(i)?;
                    self.push(", ");
                    self.expr(i)?;
                    self.push(")");
                } else {
                    self.push("JSON.parse(JSON.stringify(");
                    self.expr(i)?;
                    self.push(") ?? 'null')");
                }
            }
            13 => {
                // Classes.
                match self.r.below(6) {
                    0 => {
                        self.push("new C0(");
                        self.args(i)?;
                        self.push(")");
                    }
                    1 => {
                        self.push("new C1(");
                        self.args(i)?;
                        self.push(")");
                    }
                    2 => {
                        let c = self.pick(&["C0", "C1"]);
                        let _ = write!(self.out, "new {c}(");
                        self.args(i)?;
                        let m = self.pick(&[").m(1, 2)", ").g", ")[s0]()", ").z", ").p0"]);
                        self.push(m);
                    }
                    3 => {
                        let c = self.pick(&["C0", "C1"]);
                        let _ = write!(self.out, "{c}.s(");
                        self.args(i)?;
                        self.push(")");
                    }
                    4 => {
                        self.push("(");
                        self.expr(i)?;
                        let c = self.pick(&["C0", "C1", "Array", "Object", "Error"]);
                        let _ = write!(self.out, " instanceof {c})");
                    }
                    _ => {
                        // A class expression with a field and a method.
                        let base = if self.r.ratio(1, 2) {
                            " extends C0"
                        } else {
                            ""
                        };
                        let _ = write!(self.out, "new (class K{base} {{ f = ");
                        self.expr(Scope {
                            in_function: false,
                            in_generator: false,
                            in_async: false,
                            ..i
                        })?;
                        self.push("; k() { return this.f; } })().k()");
                    }
                }
            }
            14 => {
                // Generators.
                match self.r.below(5) {
                    0 => {
                        self.push("[...g0(");
                        self.args(i)?;
                        self.push(")]");
                    }
                    1 => {
                        self.push("[...g1(iter(");
                        self.iterable(i)?;
                        self.push("))]");
                    }
                    2 => {
                        let w = self.fresh();
                        let _ = write!(self.out, "((it{w}) => [it{w}.next().value, it{w}.next(");
                        self.expr(plain(i))?;
                        let end = self.pick(&[
                            ").value, it{w}.return('early').value, it{w}.next().done])",
                            ").done, it{w}.next(10).value])",
                        ]);
                        self.push(&end.replace("{w}", &w.to_string()));
                        self.push("(g0(4))");
                    }
                    3 => {
                        self.push("(() => { const it = g0(3); it.next(); try { it.throw(");
                        self.expr(plain(i))?;
                        self.push("); } catch (e) { return 'thrown ' + sh(e); } })()");
                    }
                    _ => {
                        self.push("Array.prototype.slice.call(");
                        self.expr(i)?;
                        self.push(")");
                    }
                }
            }
            15 => {
                // `call`, `apply` and `bind`.
                let f = self.pick(&["f0", "f1", "sh", "Math.max", "String.prototype.at"]);
                match self.r.below(3) {
                    0 => {
                        let _ = write!(self.out, "{f}.call(");
                        self.args(i)?;
                        self.push(")");
                    }
                    1 => {
                        let _ = write!(self.out, "{f}.apply(");
                        self.expr(i)?;
                        self.push(", ");
                        if self.r.ratio(3, 4) {
                            self.array(i)?;
                        } else {
                            self.expr(i)?;
                        }
                        self.push(")");
                    }
                    _ => {
                        let _ = write!(self.out, "{f}.bind(");
                        self.args(i)?;
                        self.push(")(");
                        self.args(i)?;
                        self.push(")");
                    }
                }
            }
            16 => {
                // Calls with spread, defaults and rest.
                let f = self.pick(&["f0", "C0.s", "Math.min", "Array.of"]);
                let _ = write!(self.out, "{f}(");
                self.expr(i)?;
                self.push(", ...");
                self.iterable(i)?;
                self.push(")");
            }
            17 => {
                // Guarded reads, the way code without optional chaining
                // (not on main yet) writes them.
                let w = self.fresh();
                let _ = write!(self.out, "((t{w}) => t{w} == null ? undefined : t{w}");
                self.member(plain(i))?;
                self.push(")(");
                self.expr(i)?;
                self.push(")");
            }
            18 => {
                // A property read.
                self.push("(");
                self.expr(i)?;
                self.push(")");
                self.member(i)?;
            }
            19 => {
                // An arrow or function expression called at once.
                if self.r.ratio(1, 2) {
                    self.push("((a = 1, ...b) => [a, b.length, ");
                    self.expr(Scope {
                        in_function: false,
                        in_generator: false,
                        in_async: false,
                        ..i
                    })?;
                    self.push("])(");
                } else {
                    self.push("(function (a, b) { ");
                    self.body(Scope {
                        in_function: true,
                        in_generator: false,
                        in_async: false,
                        in_loop: false,
                        ..i
                    })?;
                    self.push(" })(");
                }
                self.args(i)?;
                self.push(")");
            }
            20 if s.in_function => {
                let a = self.pick(&["arguments.length", "arguments[0]", "[...arguments]"]);
                self.push(a);
            }
            21 if s.in_generator => {
                if self.r.ratio(1, 4) {
                    self.push("(yield* ");
                    self.iterable(i)?;
                    self.push(")");
                } else {
                    self.push("(yield ");
                    self.expr(i)?;
                    self.push(")");
                }
            }
            22 if s.in_async => {
                self.push("(await ");
                if self.r.ratio(1, 3) {
                    self.push("Promise.resolve(");
                    self.expr(i)?;
                    self.push(")");
                } else {
                    self.expr(i)?;
                }
                self.push(")");
            }
            23 => {
                // Symbols as keys and values.
                match self.r.below(4) {
                    0 => {
                        self.push("({[s0]: ");
                        self.expr(i)?;
                        self.push("})[s0]");
                    }
                    1 => {
                        let d = self.pick(STRINGS);
                        let _ = write!(self.out, "Symbol({d:?}).description");
                    }
                    2 => self.push("Symbol.for('k') === Symbol.for('k')"),
                    _ => {
                        self.push("[typeof Symbol.iterator, Symbol.iterator === Symbol.iterator, ");
                        self.expr(i)?;
                        self.push("]");
                    }
                }
            }
            24 => {
                // Assignment (plain or destructuring) as an expression.
                self.push("(");
                if self.r.ratio(1, 3) {
                    let v = self.r.below(VARS);
                    let w = (v + 1) % VARS;
                    let _ = write!(self.out, "[v{v}, v{w}] = [v{w}, v{v}]");
                } else {
                    self.target(i)?;
                    let op = self.pick(&["=", "+=", "??=", "||="]);
                    let _ = write!(self.out, " {op} ");
                    self.expr(i)?;
                }
                self.push(")");
            }
            25 => {
                // An async function: its promise, observed by a reaction.
                self.push("(a0(");
                self.expr(i)?;
                self.push(").then((r) => out('a0', r)), 'pending')");
            }
            26 => {
                self.push("(");
                self.expr(i)?;
                self.push(", ");
                self.expr(i)?;
                self.push(")");
            }
            27 => {
                let op = self.pick(&["typeof ", "!", "-", "void ", "~"]);
                let _ = write!(self.out, "({op}");
                self.expr(i)?;
                self.push(")");
            }
            _ => {
                self.push("(");
                self.expr(i)?;
                self.push(" ? ");
                self.expr(i)?;
                self.push(" : ");
                self.expr(i)?;
                self.push(")");
            }
        }
        Ok(())
    }

    fn atom(&mut self, s: Scope) -> Result<()> {
        match self.r.below(12) {
            0 | 1 => {
                let n = self.pick(NUMBERS);
                let _ = write!(self.out, "({n})");
            }
            2 | 3 => {
                let st = self.pick(STRINGS);
                let _ = write!(self.out, "{st:?}");
            }
            4 => {
                let a = self.pick(&["true", "false", "null", "undefined", "s0", "s1", "[]"]);
                self.push(a);
            }
            5 if s.in_function => {
                let a = self.pick(&["a", "b", "this"]);
                self.push(a);
            }
            6 if s.loop_vars > 0 => {
                let n = self.r.below(s.loop_vars as usize);
                let _ = write!(self.out, "i{n}");
            }
            7 => {
                let a = self.pick(&["[1, , 3]", "[0, 'a', [2]]", "{p0: 1, x: 'x'}", "'str'"]);
                self.push(a);
            }
            _ => {
                let v = self.r.below(VARS);
                let _ = write!(self.out, "v{v}");
            }
        }
        Ok(())
    }

    /// Something usually iterable (and sometimes not).
    fn iterable(&mut self, s: Scope) -> Result<()> {
        match self.r.below(6) {
            0 => self.array(s),
            1 => {
                let st = self.pick(STRINGS);
                let _ = write!(self.out, "{st:?}");
                Ok(())
            }
            2 => {
                let n = self.r.below(4);
                let _ = write!(self.out, "g0({n})");
                Ok(())
            }
            3 => {
                let v = self.r.below(VARS);
                let _ = write!(self.out, "v{v}");
                Ok(())
            }
            4 => {
                self.push("Object.keys(");
                self.expr(s)?;
                self.push(")");
                Ok(())
            }
            _ => self.expr(s),
        }
    }

    fn array(&mut self, s: Scope) -> Result<()> {
        self.push("[");
        let n = self.r.below(4);
        for k in 0..n {
            if k > 0 {
                self.push(", ");
            }
            match self.r.below(8) {
                0 => {} // a hole
                1 => {
                    self.push("...");
                    self.iterable(s)?;
                }
                _ => self.expr(s)?,
            }
        }
        // A hole at the end needs its own comma.
        if n > 0 && self.r.ratio(1, 8) {
            self.push(",");
        }
        self.push("]");
        Ok(())
    }

    fn object(&mut self, s: Scope) -> Result<()> {
        self.push("{");
        let n = self.r.below(4);
        for k in 0..n {
            if k > 0 {
                self.push(", ");
            }
            match self.r.below(7) {
                0 => {
                    // Spread in object literals isn't on main yet.
                    let p = self.pick(PROPS);
                    let _ = write!(self.out, "{p:?}: Object.assign({{}}, ");
                    self.expr(s)?;
                    self.push(")");
                }
                1 => {
                    self.push("[");
                    self.expr(s)?;
                    self.push("]: ");
                    self.expr(s)?;
                }
                2 => {
                    // Not on an index key: accessor elements aren't on
                    // main yet (Phase 2).
                    let p = self.pick(PROPS);
                    let p = if p == "0" { "p0" } else { p };
                    let _ = write!(self.out, "get {p}() {{ return ");
                    self.expr(Scope {
                        in_generator: false,
                        in_async: false,
                        ..s
                    })?;
                    self.push("; }");
                }
                3 => {
                    let p = self.pick(PROPS);
                    let _ = write!(self.out, "{p}(...r) {{ return r.length; }}");
                }
                _ => {
                    let p = self.pick(PROPS);
                    let _ = write!(self.out, "{p:?}: ");
                    self.expr(s)?;
                }
            }
        }
        self.push("}");
        Ok(())
    }

    fn array_method(&mut self, s: Scope) -> Result<()> {
        // Parenthesized whole, since `.length = n` is an assignment.
        self.push("((");
        if self.r.ratio(2, 3) {
            self.array(s)?;
        } else {
            self.expr(s)?;
        }
        self.push(")");
        let cb = Scope {
            in_function: false,
            in_generator: false,
            in_async: false,
            loop_vars: 0,
            ..s
        };
        match self.r.below(16) {
            0 => {
                self.push(".map((x, k) => (");
                self.expr(cb)?;
                self.push("))");
            }
            1 => {
                self.push(".filter((x) => (");
                self.expr(cb)?;
                self.push("))");
            }
            2 => {
                self.push(".reduce((acc, x) => acc + ");
                self.expr(cb)?;
                self.push(", ");
                self.expr(s)?;
                self.push(")");
            }
            3 => {
                self.push(".forEach((x, k, arr) => out('each ' + k, x))");
            }
            4 => {
                // A consistent comparator, so the order is the spec's.
                self.push(
                    ".sort((p, q) => (String(p) < String(q) ? -1 : String(p) > String(q) ? 1 : 0))",
                );
            }
            5 => {
                self.push(".slice(");
                self.args(s)?;
                self.push(")");
            }
            6 => {
                self.push(".splice(");
                self.args(s)?;
                self.push(")");
            }
            7 => {
                let m = self.pick(&[
                    ".indexOf(",
                    ".includes(",
                    ".lastIndexOf(",
                    ".push(",
                    ".unshift(",
                    ".fill(",
                    ".concat(",
                ]);
                self.push(m);
                self.expr(s)?;
                self.push(")");
            }
            8 => {
                let m = self.pick(&[
                    ".join(",
                    ".join('-'",
                    ".reverse(",
                    ".pop(",
                    ".shift(",
                    ".keys().next(",
                    ".entries().next(",
                ]);
                self.push(m);
                self.push(")");
            }
            9 => {
                let m = self.pick(&[".find(", ".findIndex(", ".some(", ".every("]);
                self.push(m);
                self.push("(x) => (");
                self.expr(cb)?;
                self.push("))");
            }
            10 => {
                self.push(".length = ");
                let n = self.pick(&["0", "1", "3", "-1", "1.5"]);
                self.push(n);
            }
            11 => {
                self.push(".at(");
                self.expr(s)?;
                self.push(")");
            }
            12 => self.push(".keys().next().done"),
            13 => {
                self.push(".lastIndexOf(");
                self.args(s)?;
                self.push(")");
            }
            14 => self.push(".toString()"),
            _ => {
                let w = self.fresh();
                let _ = write!(self.out, ".map(function (x{w}) {{ return this; }}, ");
                self.expr(s)?;
                self.push(")");
            }
        }
        self.push(")");
        Ok(())
    }

    fn string_method(&mut self, s: Scope) -> Result<()> {
        self.push("(String(");
        self.expr(s)?;
        self.push(")");
        match self.r.below(10) {
            0 => {
                let m = self.pick(&[
                    ".toUpperCase()",
                    ".toLowerCase()",
                    ".trim()",
                    ".length",
                    ".split('')",
                    ".codePointAt(0)",
                ]);
                self.push(m);
            }
            1 => {
                let m = self.pick(&[".padStart(", ".padEnd("]);
                let n = self.r.below(8);
                let _ = write!(self.out, "{m}{n}, ");
                self.expr(s)?;
                self.push(")");
            }
            2 => {
                let n = self.r.below(4);
                let _ = write!(self.out, ".repeat({n})");
            }
            3 => {
                let m = self.pick(&[
                    ".at(",
                    ".charAt(",
                    ".charCodeAt(",
                    ".codePointAt(",
                    ".indexOf(",
                    ".includes(",
                    ".startsWith(",
                    ".endsWith(",
                    ".split(",
                ]);
                self.push(m);
                self.expr(s)?;
                self.push(")");
            }
            4 => {
                let m = self.pick(&[".slice(", ".substring(", ".concat("]);
                self.push(m);
                self.args(s)?;
                self.push(")");
            }
            5 => {
                self.push(".indexOf(");
                self.expr(s)?;
                self.push(", ");
                self.expr(s)?;
                self.push(")");
            }
            6 => self.push(".toString()"),
            7 => self.push(".valueOf()"),
            _ => {
                self.push(".split(");
                let sep = self.pick(STRINGS);
                let _ = write!(self.out, "{sep:?}).join('|')");
            }
        }
        self.push(")");
        Ok(())
    }

    /// `.p` or `[expr]` after an expression.
    fn member(&mut self, s: Scope) -> Result<()> {
        if self.r.ratio(1, 3) {
            self.push("[");
            self.expr(s)?;
            self.push("]");
        } else {
            let p = self.pick(PROPS);
            let p = if p == "0" { "p0" } else { p };
            let _ = write!(self.out, ".{p}");
        }
        Ok(())
    }

    fn args(&mut self, s: Scope) -> Result<()> {
        let n = self.r.below(4);
        for k in 0..n {
            if k > 0 {
                self.push(", ");
            }
            if self.r.ratio(1, 8) {
                self.push("...");
                self.iterable(s)?;
            } else {
                self.expr(s)?;
            }
        }
        Ok(())
    }

    /// An assignment target: a binding or a property of one.
    fn target(&mut self, s: Scope) -> Result<()> {
        let v = self.r.below(VARS);
        let _ = write!(self.out, "v{v}");
        if self.r.ratio(1, 2) {
            self.member(s)?;
        }
        Ok(())
    }

    /// A destructuring pattern binding fresh names, which it returns.
    fn pattern(&mut self, s: Scope, names: &mut Vec<String>, depth: u32) -> Result<()> {
        let array = self.r.ratio(1, 2);
        self.push(if array { "[" } else { "{" });
        let n = self.r.below(3) + 1;
        for k in 0..n {
            if k > 0 {
                self.push(", ");
            }
            let last = k + 1 == n;
            if last && self.r.ratio(1, 4) {
                let w = self.fresh();
                let _ = write!(self.out, "...d{w}");
                names.push(format!("d{w}"));
                break;
            }
            if array && self.r.ratio(1, 6) {
                continue; // an elision
            }
            if !array {
                let p = self.pick(PROPS);
                let _ = write!(self.out, "{p:?}: ");
            }
            if depth > 0 && self.r.ratio(1, 4) {
                self.pattern(s, names, depth - 1)?;
            } else {
                let w = self.fresh();
                let _ = write!(self.out, "d{w}");
                names.push(format!("d{w}"));
            }
            if self.r.ratio(1, 3) {
                self.push(" = ");
                self.expr(s)?;
            }
        }
        self.push(if array { "]" } else { "}" });
        Ok(())
    }

    fn body(&mut self, s: Scope) -> Result<()> {
        let n = self.r.below(4);
        for _ in 0..n {
            self.stmt(s)?;
        }
        if s.in_function && self.r.ratio(2, 3) {
            self.push("return ");
            self.expr(s)?;
            self.push("; ");
        }
        Ok(())
    }

    fn block(&mut self, s: Scope) -> Result<()> {
        self.push("{ ");
        let n = self.r.below(3);
        for _ in 0..n {
            self.stmt(s)?;
        }
        self.push("} ");
        Ok(())
    }

    fn stmt(&mut self, s: Scope) -> Result<()> {
        if self.budget == 0 {
            return Ok(());
        }
        self.budget -= 1;
        let nested = s.depth > 0;
        let i = Scope {
            depth: s.depth.saturating_sub(1),
            ..s
        };
        match self.r.below(16) {
            0..=3 => {
                let w = self.fresh();
                let _ = write!(self.out, "out('{w}', ");
                self.expr(i)?;
                self.push("); ");
            }
            4 => {
                self.target(i)?;
                self.push(" = ");
                self.expr(i)?;
                self.push("; ");
            }
            5 => {
                // A destructuring declaration, its names printed.
                let mut names = Vec::new();
                self.push("{ let ");
                self.pattern(i, &mut names, 1)?;
                self.push(" = iter(");
                if self.r.ratio(1, 2) {
                    self.iterable(i)?;
                } else {
                    self.expr(i)?;
                }
                self.push(")");
                let _ = write!(
                    self.out,
                    "; out('destructured', [{}]); }} ",
                    names.join(", ")
                );
            }
            6 if nested => {
                // The iterator protocol by hand (for-of isn't on main
                // yet), maybe labelled, maybe left early.
                let n = s.loop_vars;
                let label = self.r.ratio(1, 4);
                let _ = write!(self.out, "{{ const it{n} = iter(");
                self.iterable(i)?;
                let _ = write!(self.out, ")[Symbol.iterator](); ");
                if label {
                    let _ = write!(self.out, "L{n}: ");
                }
                let _ = write!(
                    self.out,
                    "for (let r{n} = it{n}.next(), c{n} = 0; !r{n}.done && c{n} < 6; r{n} = it{n}.next(), c{n}++) {{ const i{n} = r{n}.value; "
                );
                let inner = Scope {
                    in_loop: true,
                    loop_vars: n + 1,
                    ..i
                };
                if label && self.r.ratio(1, 2) {
                    let _ = write!(self.out, "if (i{n}) break L{n}; ");
                }
                self.stmt(inner)?;
                self.stmt(inner)?;
                self.push("} } ");
            }
            7 if nested => {
                // Own keys by index (for-in isn't on main yet).
                let n = s.loop_vars;
                let _ = write!(self.out, "for (let k{n} = 0, ks{n} = Object.keys(");
                self.expr(i)?;
                let _ = write!(
                    self.out,
                    "); k{n} < ks{n}.length; k{n}++) {{ const i{n} = ks{n}[k{n}]; "
                );
                self.block(Scope {
                    in_loop: true,
                    loop_vars: n + 1,
                    ..i
                })?;
                self.push("} ");
            }
            8 if nested => {
                let n = s.loop_vars;
                let c = self.r.below(4);
                let _ = write!(self.out, "for (let i{n} = 0; i{n} < {c}; i{n}++) ");
                self.block(Scope {
                    in_loop: true,
                    loop_vars: n + 1,
                    ..i
                })?;
            }
            9 if s.in_loop => {
                let kw = self.pick(&["break", "continue"]);
                self.push("if (");
                self.expr(i)?;
                let _ = write!(self.out, ") {kw}; ");
            }
            10 if nested => {
                self.push("switch (");
                self.expr(i)?;
                self.push(") { ");
                let n = self.r.below(3);
                for _ in 0..n {
                    self.push("case ");
                    self.atom(i)?;
                    self.push(": ");
                    self.stmt(i)?;
                    if self.r.ratio(1, 2) {
                        self.push("break; ");
                    }
                }
                if self.r.ratio(1, 2) {
                    self.push("default: ");
                    self.stmt(i)?;
                }
                self.push("} ");
            }
            11 if nested => {
                self.push("try ");
                self.block(i)?;
                let finally = self.r.ratio(1, 3);
                if !finally || self.r.ratio(1, 2) {
                    self.push("catch ({ name }) { out('caught', name); } ");
                }
                if finally {
                    self.push("finally ");
                    self.block(i)?;
                }
            }
            12 => {
                // A throw (by condition), so most statements go on.
                self.push("if (");
                self.expr(i)?;
                self.push(") throw ");
                let e = self.pick(&["new TypeError(", "new RangeError(", "new Error(", "("]);
                self.push(e);
                self.expr(i)?;
                self.push("); ");
            }
            13 if s.in_function => {
                self.push("if (");
                self.expr(i)?;
                self.push(") return ");
                self.expr(i)?;
                self.push("; ");
            }
            14 => {
                // Promise reactions run after the script, in order.
                let w = self.fresh();
                let how = self.pick(&["resolve", "reject"]);
                let _ = write!(self.out, "Promise.{how}(");
                self.expr(i)?;
                let _ = write!(
                    self.out,
                    ").then((r) => out('then {w}', r), (e) => out('rejected {w}', e)); "
                );
            }
            15 if nested && !s.in_generator && !s.in_async => {
                // A local generator or async function, run at once.
                let w = self.fresh();
                if self.r.ratio(1, 2) {
                    let _ = write!(self.out, "out('lg{w}', [...(function* lg{w}(a, b) {{ ");
                    self.body(Scope {
                        in_function: true,
                        in_generator: true,
                        in_loop: false,
                        ..i
                    })?;
                    self.push("})(");
                    self.args(i)?;
                    self.push(")]); ");
                } else {
                    let _ = write!(self.out, "(async function la{w}(a, b) {{ ");
                    self.body(Scope {
                        in_function: true,
                        in_async: true,
                        in_loop: false,
                        ..i
                    })?;
                    self.push("})(");
                    self.args(i)?;
                    let _ = write!(
                        self.out,
                        ").then((r) => out('la{w}', r), (e) => out('la{w} threw', e)); "
                    );
                }
            }
            _ => {
                self.push("(");
                self.expr(i)?;
                self.push("); ");
            }
        }
        Ok(())
    }

    fn script(&mut self) -> Result<()> {
        self.push(PRELUDE);
        self.push("let v0, v1, v2, v3;\n");
        for v in 0..VARS {
            self.push(CATCH_OPEN);
            let _ = write!(self.out, "v{v} = ");
            self.expr(Scope {
                depth: 2,
                ..Scope::default()
            })?;
            self.push("; ");
            self.push(CATCH_CLOSE);
        }
        while self.budget > 0 {
            self.push(CATCH_OPEN);
            self.stmt(Scope {
                depth: 3,
                ..Scope::default()
            })?;
            self.push(CATCH_CLOSE);
        }
        self.push("out('end', [v0, v1, v2, v3]);\n");
        Ok(())
    }
}

/// What one run did, in a form that compares exactly.
#[derive(Debug, PartialEq)]
enum Run {
    Done {
        printed: Vec<String>,
        end: String,
    },
    /// Timing- or size-dependent: not compared.
    Skip(String),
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
            let line: Vec<String> = args.iter().map(|v| format!("{v:?}")).collect();
            let mut sink = sink.borrow_mut();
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
        Err(Error::Terminated) => return Run::Skip("terminated".into()),
        Err(Error::OutOfMemory) => return Run::Skip("out of memory".into()),
        Err(Error::Unsupported(what)) => {
            assert!(
                !what.starts_with("internal error"),
                "compiler output failed verification: {what}\n{source}"
            );
            return Run::Skip(what);
        }
        Err(Error::Syntax { message, .. }) => format!("syntax: {message}"),
        Err(Error::Uncaught { name, .. }) => format!("uncaught {name:?}"),
    };
    let printed = printed.borrow().clone();
    Run::Done { printed, end }
}

fuzz_target!(|data: &[u8]| {
    let mut g = Gen {
        r: Src::new(data),
        out: String::new(),
        budget: 30,
        fresh: 0,
    };
    let hash = g.r.hash();
    let _ = g.script();
    let source = g.out;
    if let Some(dir) = std::env::var_os("GEN_FEATURES_DIR") {
        let path = std::path::Path::new(&dir).join(format!("{hash:016x}.js"));
        let _ = std::fs::write(path, &source);
    }
    let dump = std::env::var_os("GEN_FEATURES_DUMP").is_some();
    let big = run(&source, 32, false);
    if let Run::Skip(_) = big {
        if dump {
            eprintln!("---\n{source}=> {big:?}");
        }
        return;
    }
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
