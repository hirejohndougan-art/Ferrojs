//! The built-in library workloads of `benches/builtins.rs` (side task,
//! D-136): `JSON`, `Array.prototype.sort`, `String.prototype` methods,
//! `Object` reflection, `Math` and number formatting. These are Phase 1
//! built-ins whose own loops no benchmark measured: `scaling` covers
//! `push`, `pop`, `join` and the callback methods, `interp` covers the
//! bytecode around them.
//!
//! Kept here so a unit test can check that each workload runs to
//! completion and returns what Node.js returns: a workload that threw (or
//! reached a built-in that isn't finished) would still be measured, and
//! the benchmark would time the wrong thing.

/// One benchmark: its id in `benches/builtins.rs`, the source of `f(n)`,
/// the argument, and the number `f(n)` returns (checked against Node.js).
pub struct Workload {
    pub id: &'static str,
    pub source: &'static str,
    pub n: i32,
    pub expect: f64,
}

/// `n` small records (number, string, nested array with `true` and
/// `null`, a fraction) serialized by `JSON.stringify`.
pub const STRINGIFY: &str = "function f(n) { 'use strict'; const a = []; \
     for (let i = 0; i < n; i++) a.push({ id: i, name: 'item' + i, tags: ['x', i % 7, true, null], v: i / 4 }); \
     return JSON.stringify(a).length; }";

/// The JSON text of `n` such records, built once and parsed three times
/// by `JSON.parse`; the result is read back so the parse can't be skipped.
pub const PARSE: &str = "function f(n) { 'use strict'; const parts = []; \
     for (let i = 0; i < n; i++) parts.push('{\"id\":' + i + ',\"name\":\"item' + i + \
     '\",\"tags\":[\"x\",' + (i % 7) + ',true,null],\"v\":' + (i / 4) + '}'); \
     const text = '[' + parts.join() + ']'; let s = 0; \
     for (let r = 0; r < 3; r++) { const v = JSON.parse(text); \
     for (let i = 0; i < v.length; i++) s += v[i].id + v[i].tags[1]; } return s; }";

/// Pseudo-random numbers (a fixed linear congruential sequence) sorted
/// with a comparator, then checked for order.
pub const SORT_COMPARE: &str = "function f(n) { 'use strict'; let x = 12345; const a = []; \
     for (let i = 0; i < n; i++) { x = (x * 1103 + 12345) % 65536; a.push(x); } \
     a.sort(function (p, q) { return p - q; }); let ok = 0; \
     for (let i = 1; i < n; i++) if (a[i - 1] <= a[i]) ok++; return ok + a[0]; }";

/// The same kind of numbers sorted without a comparator: every comparison
/// converts both numbers to strings.
pub const SORT_DEFAULT: &str = "function f(n) { 'use strict'; let x = 777; const a = []; \
     for (let i = 0; i < n; i++) { x = (x * 1103 + 12345) % 65536; a.push(x); } \
     a.sort(); return a.indexOf(a[n >> 1]) + a.length; }";

/// The common `String.prototype` methods on a 43-unit string, every
/// iteration.
pub const STRING_METHODS: &str = "function f(n) { 'use strict'; \
     const s = '  The quick brown fox jumps over the lazy dog  '; let c = 0; \
     for (let i = 0; i < n; i++) { const t = s.trim(); \
     c += t.indexOf('fox') + t.slice(4, 9).length + t.toUpperCase().charCodeAt(i % 40) + t.split(' ').length; \
     if (t.includes('lazy') && t.startsWith('The')) c += t.padStart(50, '-').length; \
     c += t.lastIndexOf('o') + t.substring(2, 5).length; } return c; }";

/// `Object.keys`, `values`, `entries` and `assign` over a 16-property
/// object, every iteration.
pub const OBJECT_REFLECT: &str = "function f(n) { 'use strict'; const o = {}; \
     for (let i = 0; i < 16; i++) o['k' + i] = i; let c = 0; \
     for (let i = 0; i < n; i++) { const k = Object.keys(o); const v = Object.values(o); \
     const e = Object.entries(o); const t = Object.assign({}, o); \
     c += k.length + v[i % 16] + e[i % 16][1] + t.k3; } return c; }";

/// Seven `Math` functions per iteration, on integers and fractions.
pub const MATH: &str = "function f(n) { 'use strict'; let s = 0; \
     for (let i = 0; i < n; i++) { s += Math.floor(i / 3) + Math.sqrt(i) + Math.max(i, 7, 3) \
     - Math.min(i, 5) + Math.abs(5 - i) + Math.round(i / 7) + Math.trunc(-i / 9); } \
     return Math.floor(s); }";

/// Number to string (`toFixed`, `String`, `toString(16)`) and string to
/// number (`parseInt`, `parseFloat` with an exponent), every iteration.
pub const NUMBER_FORMAT: &str = "function f(n) { 'use strict'; let c = 0; \
     for (let i = 0; i < n; i++) { c += (i / 7).toFixed(3).length + String(i * 1.5).length \
     + parseInt('' + i * 13, 10) + parseFloat((i / 4) + 'e1') + (i * 31).toString(16).length; } \
     return c; }";

/// A queue over a dense array of numbers and strings: `unshift`,
/// `splice` and `shift` each move about `n` elements inside the store
/// (one memmove, `elements::move_dense`), then the array is drained
/// with `shift`. Not a scaling pair: a queue built on `shift` is
/// quadratic by nature.
pub const ARRAY_MOVES: &str = "function f(n) { 'use strict'; const a = []; \
     for (let i = 0; i < n; i++) a.push(i % 2 ? 'x' + i : i); let s = 0; \
     for (let i = 0; i < n; i++) { a.unshift(i); a.splice(n >> 1, 1); const v = a.shift(); \
     s += typeof v === 'number' ? v : v.length; a.push(v); } \
     while (a.length) { const v = a.shift(); s += typeof v === 'number' ? v : 1; } return s; }";

/// Every workload, in benchmark order. `_n`/`_2n` pairs are scaling
/// workloads (task 1.16, D-066): a `JSON` path that is quadratic in the
/// size of the data fails the gate. The sorts are not paired: N log N
/// reads about 2.2x at these sizes, which is the scaling limit itself.
pub const WORKLOADS: &[Workload] = &[
    Workload {
        id: "json_stringify_n",
        source: STRINGIFY,
        n: 200,
        expect: 12_141.0,
    },
    Workload {
        id: "json_stringify_2n",
        source: STRINGIFY,
        n: 400,
        expect: 24_541.0,
    },
    Workload {
        id: "json_parse_n",
        source: PARSE,
        n: 200,
        expect: 61_482.0,
    },
    Workload {
        id: "json_parse_2n",
        source: PARSE,
        n: 400,
        expect: 242_991.0,
    },
    Workload {
        id: "sort_compare",
        source: SORT_COMPARE,
        n: 500,
        expect: 515.0,
    },
    Workload {
        id: "sort_default",
        source: SORT_DEFAULT,
        n: 500,
        expect: 750.0,
    },
    Workload {
        id: "string_methods",
        source: STRING_METHODS,
        n: 200,
        expect: 38_555.0,
    },
    Workload {
        id: "object_reflect",
        source: OBJECT_REFLECT,
        n: 200,
        expect: 6736.0,
    },
    Workload {
        id: "math",
        source: MATH,
        n: 1000,
        expect: 1_192_606.0,
    },
    Workload {
        id: "number_format",
        source: NUMBER_FORMAT,
        n: 200,
        expect: 310_963.0,
    },
    Workload {
        id: "array_moves",
        source: ARRAY_MOVES,
        n: 500,
        expect: 234_248.0,
    },
];

/// Stack slots the benchmark gives the engine.
pub const STACK_SLOTS: u32 = 1 << 12;

/// The workload with this id. Panics if there is none, so a renamed
/// benchmark can't silently lose its check.
pub fn workload(id: &str) -> &'static Workload {
    WORKLOADS
        .iter()
        .find(|w| w.id == id)
        .unwrap_or_else(|| panic!("no builtins workload {id}"))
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
