//! The control-flow and closure workloads of `benches/control.rs` (side
//! task, D-132), kept here so a unit test can check that each one runs to
//! completion and returns what Node.js returns. A workload that threw
//! would still be measured, and the benchmark would time the wrong thing.

/// One benchmark: its id in `benches/control.rs`, the source of `f(n)`,
/// the argument, and the number `f(n)` returns (checked against Node.js).
pub struct Workload {
    pub id: &'static str,
    pub source: &'static str,
    pub n: i32,
    pub expect: f64,
}

/// Construct, throw and catch an `Error` object every iteration.
pub const THROW_CATCH: &str = "function f(n) { 'use strict'; let c = 0; \
     for (let i = 0; i < n; i++) { try { throw new TypeError('t'); } \
     catch (e) { if (e instanceof TypeError) c++; } } return c; }";

/// Throw a primitive on every other iteration; the catch reads it.
pub const THROW_VALUE: &str = "function f(n) { 'use strict'; let s = 0; \
     for (let i = 0; i < n; i++) { try { if (i % 2 === 0) throw i; s -= 1; } \
     catch (e) { s += e; } } return s; }";

/// A `finally` block left normally and by `continue`.
pub const FINALLY: &str = "function f(n) { 'use strict'; let s = 0; \
     for (let i = 0; i < n; i++) { try { if (i % 3 === 0) continue; \
     if (i % 3 === 1) { s += 2; } else { s += 3; } } finally { s += 1; } } return s; }";

/// A fresh arrow function per iteration that captures the loop's `let`
/// (a new binding per iteration), called once.
pub const CLOSURES: &str = "function f(n) { 'use strict'; let s = 0; \
     for (let i = 0; i < n; i++) { const g = (x) => x + i; s += g(1); } return s; }";

/// One inner function that reads and writes a captured variable.
pub const UPVALUES: &str = "function f(n) { 'use strict'; let count = 0; \
     function bump(k) { count += k; return count; } \
     let s = 0; for (let i = 0; i < n; i++) s = bump(i % 5); return s + count; }";

/// Naive recursive Fibonacci: 1,973 calls, independent of `n`.
pub const RECURSION: &str = "function f(n) { 'use strict'; \
     function fib(k) { return k < 2 ? k : fib(k - 1) + fib(k - 2); } return fib(15) + n; }";

/// Throw from nine frames down, caught in `f`, every iteration.
pub const UNWIND: &str = "function f(n) { 'use strict'; \
     function down(k) { if (k === 0) throw k; return down(k - 1) + 1; } \
     let c = 0; for (let i = 0; i < n; i++) { try { down(8); } catch (e) { c += e + 1; } } \
     return c; }";

/// Recurse `n` frames deep, then throw once: the unwind must be linear in
/// the depth.
pub const DEEP_UNWIND: &str = "function f(n) { 'use strict'; \
     function down(k) { if (k === 0) throw 7; return down(k - 1) + 1; } \
     try { return down(n); } catch (e) { return e; } }";

/// Stack slots the benchmark gives the engine: room for the 800-frame
/// unwind.
pub const STACK_SLOTS: u32 = 1 << 15;

/// Every workload, in benchmark order. `_n`/`_2n` pairs are scaling
/// workloads (task 1.16, D-066).
pub const WORKLOADS: &[Workload] = &[
    Workload {
        id: "throw_catch_n",
        source: THROW_CATCH,
        n: 500,
        expect: 500.0,
    },
    Workload {
        id: "throw_catch_2n",
        source: THROW_CATCH,
        n: 1000,
        expect: 1000.0,
    },
    Workload {
        id: "throw_value",
        source: THROW_VALUE,
        n: 1000,
        expect: 249_000.0,
    },
    Workload {
        id: "finally",
        source: FINALLY,
        n: 1000,
        expect: 2665.0,
    },
    Workload {
        id: "closures",
        source: CLOSURES,
        n: 1000,
        expect: 500_500.0,
    },
    Workload {
        id: "upvalues",
        source: UPVALUES,
        n: 1000,
        expect: 4000.0,
    },
    Workload {
        id: "recursion",
        source: RECURSION,
        n: 0,
        expect: 610.0,
    },
    Workload {
        id: "unwind",
        source: UNWIND,
        n: 200,
        expect: 200.0,
    },
    Workload {
        id: "deep_unwind_n",
        source: DEEP_UNWIND,
        n: 400,
        expect: 7.0,
    },
    Workload {
        id: "deep_unwind_2n",
        source: DEEP_UNWIND,
        n: 800,
        expect: 7.0,
    },
];

/// The workload with this id. Panics if there is none, so a renamed
/// benchmark can't silently lose its check.
pub fn workload(id: &str) -> &'static Workload {
    WORKLOADS
        .iter()
        .find(|w| w.id == id)
        .unwrap_or_else(|| panic!("no control workload {id}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferrojs_compiler::compile_function_source;
    use ferrojs_value::Value;
    use ferrojs_vm::interp::Outcome;
    use ferrojs_vm::{Vm, VmOptions};

    #[test]
    fn every_workload_returns_what_node_returns() {
        for w in WORKLOADS {
            let mut vm = Vm::new(VmOptions {
                stack_slots: STACK_SLOTS,
                ..VmOptions::default()
            })
            .expect("a heap");
            let f = compile_function_source(w.source).expect("compiles");
            let t = vm.load(&f).expect("loads");
            vm.init().expect("a heap");
            match vm.call_template(t, Value::UNDEFINED, &[Value::from_i32(w.n)]) {
                Outcome::Returned(v) => {
                    assert_eq!(v.as_number(), Some(w.expect), "{}", w.id)
                }
                _ => panic!("{} did not return", w.id),
            }
        }
    }

    #[test]
    fn ids_are_unique_and_pairs_are_complete() {
        for (i, w) in WORKLOADS.iter().enumerate() {
            assert!(WORKLOADS[..i].iter().all(|o| o.id != w.id), "{}", w.id);
            if let Some(base) = w.id.strip_suffix("_2n") {
                let small = workload(&format!("{base}_n"));
                assert_eq!(small.source, w.source);
                assert_eq!(small.n * 2, w.n, "{}", w.id);
            }
        }
    }
}
