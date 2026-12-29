//! The interpreter workloads of `benches/interp.rs` (task 1.7b, D-047, and
//! the Phase 1 tasks after it), kept here so a unit test can check that
//! each one runs to completion and returns what Node.js returns, as
//! `control` does for `benches/control.rs` (D-132). A workload that threw
//! early would still be measured, and the benchmark would time the wrong
//! thing.

/// What a workload is compiled as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A single function `f(n)`, called with `n = 1000`.
    Function,
    /// A whole script (the argument is ignored).
    Script,
}

/// One benchmark: its id in `benches/interp.rs`, the source, how it is
/// compiled, and what it produces (checked against Node.js).
pub struct Workload {
    pub id: &'static str,
    pub source: &'static str,
    pub kind: Kind,
    pub expect: Expect,
}

/// What a workload's run must produce.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Expect {
    /// `f(1000)` returns this number.
    Number(f64),
    /// After the script, global `n` holds this number and global `s` is a
    /// string of this length.
    Globals { n: f64, s_len: usize },
}

/// The argument every function workload is called with.
pub const N: i32 = 1000;

/// 1,000 iterations, each with a call and a return.
pub const LOOP_WITH_CALLS: &str = "function f(n) { function sq(x) { return x * x; } \
     let s = 0; for (let i = 0; i < n; i++) s += sq(i) % 7; return s; }";

/// 200 iterations over global `var`s and a global `let`, each with a
/// string concatenation (task 1.7c, D-050).
pub const GLOBAL_STRINGS: &str = "var s = '', n = 0; let k = 3; \
     for (var i = 0; i < 200; i++) { n = n + i * k; s = s + 'x'; }";

/// 1,000 iterations of named and keyed property reads and writes on a
/// small object, plus a method call (task 1.7e, D-053).
pub const PROPERTIES: &str = "function f(n) { 'use strict'; \
     const o = { x: 0, y: 1, k: { v: 2 }, m() { return this.y; } }; \
     for (let i = 0; i < n; i++) { o.x = o.x + o.k.v; o['y'] += i % 3; o[i % 8] = i; } \
     return o.x + o.m() + o[3]; }";

/// 1,000 iterations of a getter read and a setter write (task 1.8e): each
/// an accessor call from a property op.
pub const ACCESSORS: &str = "function f(n) { 'use strict'; \
     const o = { v: 0, get x() { return this.v; }, set x(a) { this.v = a; } }; \
     for (let i = 0; i < n; i++) { o.x = o.x + 1; } \
     return o.x; }";

/// 1,000 calls of a sloppy function that makes a mapped arguments object,
/// writes a mapped parameter and reads elements and `length` (task 1.12d).
pub const ARGUMENTS: &str =
    "function f(n) { function g(a, b) { a = a + arguments[1]; return a + arguments.length; } \
     let s = 0; for (let i = 0; i < n; i++) s += g(i, 2, 3) % 7; return s; }";

/// 1,000 iterations of an array literal, a spread call and a rest
/// parameter (task 1.12b).
pub const ARRAYS: &str = "function f(n) { 'use strict'; \
     function g(a, ...r) { return a + r[0] + r.length; } \
     let s = 0; for (let i = 0; i < n; i++) { const a = [i, 1, 2]; s += g(...a); } \
     return s; }";

/// 1,000 iterations of an array pattern (the iterator protocol), an object
/// pattern with a default and a swap (task 1.12c).
pub const DESTRUCTURING: &str = "function f(n) { 'use strict'; let s = 0, p = 1, q = 2; \
     for (let i = 0; i < n; i++) { const [a, b] = [i, 1]; const { x, y = 2 } = { x: a }; \
     [p, q] = [q, p]; s += a + b + x + y + p; } return s; }";

/// A generator yielding 1,000 values, drained with `next` (each a
/// suspension, a resume and an iterator result), half of them through
/// `yield*` (task 1.12f).
pub const GENERATORS: &str = "function f(n) { 'use strict'; \
     function* inner(k) { for (let i = 0; i < k; i++) yield i; } \
     function* g(k) { for (let i = 0; i < k; i++) yield i; yield* inner(k); } \
     let s = 0, r; const it = g(n / 2); \
     while (!(r = it.next()).done) s += r.value; return s; }";

/// 1,000 async calls, each running to its first `await` (the promise, the
/// frame object, the await reactions and a queued job, which the benchmark
/// doesn't run; task 1.12g).
pub const ASYNC_CALLS: &str = "function f(n) { 'use strict'; \
     async function a(x) { const y = await x; return y; } \
     let s = 0; for (let i = 0; i < n; i++) { a(i); s += i; } return s; }";

/// 1,000 `new` expressions on a derived class (a `super()` call into the
/// base constructor, a public field initialiser in each class) and a
/// method call that reaches the base method through `super.m()`
/// (task 1.12e).
pub const CLASSES: &str = "function f(n) { 'use strict'; \
     class A { a = 1; constructor(x) { this.x = x; } m() { return this.x + this.a; } } \
     class B extends A { b = 2; constructor(x) { super(x); } m() { return super.m() + this.b; } } \
     let s = 0; for (let i = 0; i < n; i++) s += new B(i).m() % 7; return s; }";

const fn function(id: &'static str, source: &'static str, expect: f64) -> Workload {
    Workload {
        id,
        source,
        kind: Kind::Function,
        expect: Expect::Number(expect),
    }
}

/// Every workload, in benchmark order. The expected values come from
/// running the same source on Node.js 22.
pub const WORKLOADS: &[Workload] = &[
    function("loop_with_calls", LOOP_WITH_CALLS, 2001.0),
    Workload {
        id: "global_strings",
        source: GLOBAL_STRINGS,
        kind: Kind::Script,
        expect: Expect::Globals {
            n: 59_700.0,
            s_len: 200,
        },
    },
    function("properties", PROPERTIES, 3995.0),
    function("accessors", ACCESSORS, 1000.0),
    function("arguments", ARGUMENTS, 2999.0),
    function("arrays", ARRAYS, 502_500.0),
    function("destructuring", DESTRUCTURING, 1_003_500.0),
    function("generators", GENERATORS, 249_500.0),
    function("async_calls", ASYNC_CALLS, 499_500.0),
    function("classes", CLASSES, 3001.0),
];

/// The workload with this id. Panics if there is none, so a renamed
/// benchmark can't silently lose its check.
pub fn workload(id: &str) -> &'static Workload {
    WORKLOADS
        .iter()
        .find(|w| w.id == id)
        .unwrap_or_else(|| panic!("no interp workload {id}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferrojs_compiler::{compile_function_source, compile_script_source};
    use ferrojs_value::Value;
    use ferrojs_vm::interp::Outcome;
    use ferrojs_vm::{Vm, VmOptions};

    #[test]
    fn every_workload_returns_what_node_returns() {
        for w in WORKLOADS {
            let mut vm = Vm::new(VmOptions {
                stack_slots: 1 << 12,
                ..VmOptions::default()
            })
            .expect("a heap");
            let f = match w.kind {
                Kind::Function => compile_function_source(w.source),
                Kind::Script => compile_script_source(w.source),
            }
            .expect("compiles");
            let t = vm.load(&f).expect("loads");
            vm.init().expect("a heap");
            let v = match vm.call_template(t, Value::UNDEFINED, &[Value::from_i32(N)]) {
                Outcome::Returned(v) => v,
                _ => panic!("{} did not return", w.id),
            };
            match w.expect {
                Expect::Number(n) => assert_eq!(v.as_number(), Some(n), "{}", w.id),
                Expect::Globals { n, s_len } => {
                    let got_n = vm.global("n").and_then(Value::as_number);
                    assert_eq!(got_n, Some(n), "{}", w.id);
                    let s = vm.global("s").expect("global s");
                    let units = vm.string_units(s);
                    assert_eq!(units.map(|u| u.len()), Some(s_len), "{}", w.id)
                }
            }
        }
    }

    #[test]
    fn ids_are_unique() {
        for (i, w) in WORKLOADS.iter().enumerate() {
            assert!(WORKLOADS[..i].iter().all(|o| o.id != w.id), "{}", w.id);
            assert_eq!(workload(w.id).source, w.source);
        }
    }
}
