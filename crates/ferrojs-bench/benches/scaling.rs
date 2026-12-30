//! Scaling benchmarks (task 1.16, D-062, D-066): each workload runs at
//! size N and 2N. `benchcheck` pairs the `<workload>_n` and
//! `<workload>_2n` results and fails when the 2N count is more than
//! [`ferrojs_bench::scaling::MAX_RATIO`] times the N count, so a path
//! that is quadratic in the size of the data fails the gate even when it
//! passes every conformance test. Workloads that are known to be
//! super-linear are listed in `conformance/scaling-known.txt` until they
//! are fixed.
//!
//! Each workload is one compiled function `f(n)`; the setup (compiling,
//! loading, `Vm::init`) is outside the measured part, so the count is the
//! call alone. Sizes are chosen so the loop dominates the fixed cost of the
//! call, and so the live-set workload goes through several collections.
//!
//! Linux-only like the other benchmarks: every item is behind
//! `cfg(target_os = "linux")`, and other platforms get an empty `main`.

#[cfg(target_os = "linux")]
use std::hint::black_box;

#[cfg(target_os = "linux")]
use ferrojs_compiler::compile_function_source;
#[cfg(target_os = "linux")]
use ferrojs_value::Value;
#[cfg(target_os = "linux")]
use ferrojs_vm::interp::Outcome;
#[cfg(target_os = "linux")]
use ferrojs_vm::{Vm, VmOptions};
#[cfg(target_os = "linux")]
use gungraun::prelude::*;

/// A string built with `+=`, one unit per iteration.
#[cfg(target_os = "linux")]
const CONCAT: &str =
    "function f(n) { let s = ''; for (let i = 0; i < n; i++) s += 'x'; return s; }";

/// A string built with `+=`, then every unit read by index and compared:
/// linear only if the rope is flattened once rather than walked on every
/// read (task 1.17, D-067).
#[cfg(target_os = "linux")]
const CONCAT_INDEX: &str = "function f(n) { let s = ''; for (let i = 0; i < n; i++) s += 'x'; \
     let c = 0; for (let i = 0; i < n; i++) if (s[i] === 'x') c++; return c; }";

/// An object grown by index (indexed elements).
#[cfg(target_os = "linux")]
const INDEX_GROW: &str =
    "function f(n) { const a = {}; for (let i = 0; i < n; i++) a[i] = i; return a[n - 1]; }";

/// The same with an array (task 1.12b), whose length grows too.
#[cfg(target_os = "linux")]
const ARRAY_GROW: &str =
    "function f(n) { const a = []; for (let i = 0; i < n; i++) a[i] = i; return a[n - 1]; }";

/// An array of `n` elements copied by a spread element, a spread call and
/// a rest parameter (task 1.12b).
#[cfg(target_os = "linux")]
const SPREAD: &str = "function f(n) { function g(...r) { return r.length; } const a = []; \
     for (let i = 0; i < n; i++) a[i] = i; return g(...[...a, 1]); }";

/// An array filled by `push`, joined, and emptied by `pop` (task 1.13f,
/// D-125): the Array built-ins' own loops.
#[cfg(target_os = "linux")]
const PUSH_POP: &str = "function f(n) { const a = []; for (let i = 0; i < n; i++) a.push(i); \
     const j = a.join().length; let s = 0; while (a.length) s += a.pop(); return s + j; }";

/// The callback methods over a dense array (task 1.13g), then a sort of
/// already ordered values (linear: ordered runs need no merging).
#[cfg(target_os = "linux")]
const CALLBACKS: &str = "function f(n) { const a = []; for (let i = 0; i < n; i++) a.push(i); \
     const m = a.map(function (x) { return x * 2; }).filter(function (x) { return x % 3; }); \
     let s = m.reduce(function (p, x) { return p + x; }, 0); a.forEach(function (x) { s += x; }); \
     m.sort(function (x, y) { return x - y; }); return s + m.length; }";

/// An object with many named properties added one by one.
#[cfg(target_os = "linux")]
const MANY_PROPS: &str = "function f(n) { const o = {}; \
     for (let i = 0; i < n; i++) o['k' + i] = i; return o['k' + (n - 1)]; }";

/// A linked list that stays live while it grows: every collection marks
/// the whole list, so total GC work is linear only if collections get
/// rarer as the live set grows.
#[cfg(target_os = "linux")]
const LIVE_SET: &str = "function f(n) { let head = null; \
     for (let i = 0; i < n; i++) head = { v: i, next: head }; return head.v; }";

/// A chain of `n` promise reactions (task 1.14): `then` n times, then
/// the n jobs, each resolving the next promise. Sized so both runs stay
/// under the first collection's threshold: at 1,000 and 2,000 the pair
/// straddles the switch from no collection to two (whose own scaling the
/// live-set workload measures) and reads 2.24x.
#[cfg(target_os = "linux")]
const PROMISE_CHAIN: &str = "function f(n) { let p = Promise.resolve(0); \
     for (let i = 0; i < n; i++) p = p.then(function (v) { return v + 1; }); return 0; }";

/// `Object.keys`, `Object.values` and `Object.entries` over an object of
/// `n` named properties, each key then read back by name.
#[cfg(target_os = "linux")]
const OBJECT_KEYS: &str =
    "function f(n) { const o = {}; for (let i = 0; i < n; i++) o['k' + i] = i; \
     const k = Object.keys(o); let s = 0; for (let i = 0; i < k.length; i++) s += o[k[i]]; \
     const e = Object.entries(o); for (let i = 0; i < e.length; i++) s += e[i][1]; \
     return s + Object.values(o).length; }";

/// `n` named properties added, tested with `in` and `hasOwnProperty`,
/// then all deleted: removal must not shift or rehash the whole table
/// each time.
#[cfg(target_os = "linux")]
const DELETE_PROPS: &str =
    "function f(n) { const o = {}; for (let i = 0; i < n; i++) o['k' + i] = i; \
     let c = 0; for (let i = 0; i < n; i++) if (('k' + i) in o && o.hasOwnProperty('k' + i)) c++; \
     for (let i = 0; i < n; i++) delete o['k' + i]; return c + Object.keys(o).length; }";

/// A string of `2n` units built with `+=`, then read with `charCodeAt`,
/// `slice` and `substring` at every position (task 1.17's ropes must be
/// flattened once, not on each call).
#[cfg(target_os = "linux")]
const STRING_READS: &str = "function f(n) { let s = ''; for (let i = 0; i < n; i++) s += 'ab'; \
     let c = 0; for (let i = 0; i < s.length; i++) if (s.charCodeAt(i) === 97) c++; \
     for (let i = 0; i < n; i++) c += s.slice(i, i + 2).length + s.substring(i, i + 1).length; \
     return c; }";

/// An array of `n` numbers joined, the string split again and joined
/// with another separator.
#[cfg(target_os = "linux")]
const SPLIT_JOIN: &str = "function f(n) { const a = []; for (let i = 0; i < n; i++) a.push(i); \
     const p = a.join(',').split(','); return p.join('-').length + p.length; }";

/// `n` closures, each over its own per-iteration `let` binding, kept in an
/// array and then called.
#[cfg(target_os = "linux")]
const CLOSURES: &str = "function f(n) { const fs = []; \
     for (let i = 0; i < n; i++) fs.push(function () { return i; }); \
     let s = 0; for (let i = 0; i < fs.length; i++) s += fs[i](); return s; }";

/// `n` two-element arrays, each destructured; then copied by `slice`,
/// `concat` and `reverse` and searched by `indexOf` and `includes`.
#[cfg(target_os = "linux")]
const NESTED_ARRAYS: &str = "function f(n) { const a = []; for (let i = 0; i < n; i++) a.push([i, i]); \
     let s = 0; for (let i = 0; i < a.length; i++) { const [x, y] = a[i]; s += x + y; } \
     const b = a.slice(1).concat(a).reverse(); return s + b.indexOf(a[0]) + b.includes(a[n - 1]); }";

/// An object of `n` one-element arrays through `JSON.stringify`,
/// `JSON.parse` and `JSON.stringify` again.
#[cfg(target_os = "linux")]
const JSON_ROUNDTRIP: &str =
    "function f(n) { const o = {}; for (let i = 0; i < n; i++) o['k' + i] = [i]; \
     return JSON.stringify(JSON.parse(JSON.stringify(o))).length; }";

/// A generator of `n` values driven by `next()` by hand, then a fresh
/// one spread into an array: resuming must not copy the frame or walk
/// the values already yielded.
#[cfg(target_os = "linux")]
const GENERATOR_ITER: &str =
    "function f(n) { function* g(n) { for (let i = 0; i < n; i++) yield i; } \
     let s = 0; const it = g(n); let r = it.next(); \
     while (!r.done) { s += r.value; r = it.next(); } return s + [...g(n)].length; }";

/// `n` instances of a derived class with a field, a getter and a method,
/// each reading its neighbour and tested with `instanceof`.
#[cfg(target_os = "linux")]
const CLASS_INSTANCES: &str = "function f(n) { class P { x; constructor(v) { this.x = v; } \
     get double() { return this.x * 2; } add(o) { return this.x + o.x; } } \
     class Q extends P { constructor(v) { super(v); this.y = v; } } \
     const a = []; for (let i = 0; i < n; i++) a.push(new Q(i)); let s = 0; \
     for (let i = 1; i < a.length; i++) s += a[i].add(a[i - 1]) + a[i].double + (a[i] instanceof P); \
     return s; }";

/// Strings of length about `n` made in one call each (`repeat`,
/// `padStart`, `padEnd`, `concat` of `n` pieces), then searched once
/// (`indexOf` from the middle, `lastIndexOf`, `includes`).
#[cfg(target_os = "linux")]
const STRING_BUILDERS: &str = "function f(n) { const r = 'ab'.repeat(n); \
     const p = 'x'.padStart(n, 'yz') + 'x'.padEnd(n, 'zy'); \
     const t = []; for (let i = 0; i < n; i++) t.push(`${i % 10}`); const j = ''.concat(...t); \
     return r.length + p.length + j.length + r.indexOf('ba', n) + j.lastIndexOf('9') \
     + (p.includes('q') ? 1 : 0); }";

/// A string grown by a template literal that embeds the string so far
/// (the rope path of `+=` reached through template evaluation), then
/// every unit read by index.
#[cfg(target_os = "linux")]
const TEMPLATE_BUILD: &str =
    "function f(n) { let s = ''; for (let i = 0; i < n; i++) s = `${s}${i % 10}`; \
     let c = 0; for (let i = 0; i < n; i++) if (s[i] === '9') c++; return c + s.length; }";

/// One pass each of `toString`, `indexOf`, `lastIndexOf`, `findIndex`,
/// `some` and `every` over `n` strings.
#[cfg(target_os = "linux")]
const ARRAY_SEARCH: &str = "function f(n) { const a = []; for (let i = 0; i < n; i++) a.push('s' + i); \
     const u = a.toString().length; const i1 = a.indexOf('s' + (n - 1)); const i2 = a.lastIndexOf('s0'); \
     const k = a.findIndex(function (x) { return x === 's' + (n - 1); }); \
     return u + i1 + i2 + k + (a.some(function (x) { return x === 'q'; }) ? 1 : 0) \
     + (a.every(function (x) { return x.length > 1; }) ? 1 : 0); }";

/// `n` arguments passed by `apply` and by a spread call, read through
/// `arguments`, and given to `Math.max` and `Math.min`.
#[cfg(target_os = "linux")]
const ARGUMENTS_APPLY: &str = "function f(n) { function g() { let s = 0; \
     for (let i = 0; i < arguments.length; i++) s += arguments[i]; return s; } \
     const a = []; for (let i = 0; i < n; i++) a.push(i); \
     return g.apply(null, a) + g(...a) + Math.max(...a) + Math.min.apply(null, a); }";

/// An array rest element over `n` values and an object rest property
/// over `n` keys.
#[cfg(target_os = "linux")]
const REST_PATTERNS: &str = "function f(n) { const a = []; for (let i = 0; i < n; i++) a.push(i); \
     const [x, ...r] = a; const o = {}; for (let i = 0; i < n; i++) o['k' + i] = i; \
     const { k0, ...rest } = o; return x + r.length + k0 + Object.keys(rest).length; }";

/// Element moves that stay linear: `splice` at the end (`n` inserts and
/// `n` removals), `fill`, `reverse`, one `unshift` of `n` items and one
/// `splice` of half the array from the front.
#[cfg(target_os = "linux")]
const ARRAY_MOVES: &str = "function f(n) { const a = []; \
     for (let i = 0; i < n; i++) a.splice(a.length, 0, i); \
     const b = new Array(n).fill(1); b.reverse(); const c = []; c.unshift(...a); \
     const d = c.splice(0, n >> 1); let s = 0; \
     while (a.length) s += a.splice(a.length - 1, 1)[0]; \
     return s + b.length + c.length + d.length + c.slice().reverse()[0]; }";

/// A queue at the front: `n` `unshift`s, then `shift` until empty. Each
/// call moves every element (§23.1.3.27, §23.1.3.37 step 4b), but as one
/// memmove (D-141), which is too cheap at these sizes to show as
/// quadratic.
#[cfg(target_os = "linux")]
const SHIFT_UNSHIFT: &str =
    "function f(n) { const a = []; for (let i = 0; i < n; i++) a.unshift(i); \
     let s = 0; while (a.length) s += a.shift(); return s; }";
/// An object of `n` named properties copied by `Object.assign`, listed by
/// `Object.getOwnPropertyNames`, then frozen and tested with
/// `Object.isFrozen` (attribute changes on every property).
#[cfg(target_os = "linux")]
const OBJECT_COPY: &str =
    "function f(n) { const o = {}; for (let i = 0; i < n; i++) o['k' + i] = i; \
     const a = Object.assign({}, o); const b = Object.assign({}, a); b.extra = 1; \
     const names = Object.getOwnPropertyNames(b); Object.freeze(b); \
     return names.length + Object.isFrozen(b) + a['k' + (n - 1)] + \
     JSON.stringify(Object.getOwnPropertyDescriptor(b, 'k0')).length; }";

/// A two-byte string of `4n + 1` units through `toUpperCase`,
/// `toLowerCase`, `trim` and `split`, sliced, concatenated and read with
/// `at`; a final `indexOf` near the end.
#[cfg(target_os = "linux")]
const STRING_CASE: &str = "function f(n) { const s = ' aB\\u00e9'.repeat(n) + ' '; \
     const u = s.toUpperCase(), l = s.toLowerCase(), t = s.trim(); \
     const parts = t.split(' '); const r = u.slice(1, -1).concat(l.substring(2)); \
     let c = 0; for (let i = 0; i < l.length; i += 7) if (l.at(i) === 'b') c++; \
     return u.length + l.length + t.length + parts.length + r.length + c + \
     s.indexOf('\\u00e9 ', s.length - 3); }";

/// An array with a hole at every odd index (`2n` long), read by the
/// callback methods, `indexOf`, `join` and `in`, which must skip holes
/// without scanning past the end.
#[cfg(target_os = "linux")]
const SPARSE_ARRAY: &str =
    "function f(n) { const a = []; for (let i = 0; i < n; i++) a[2 * i] = i; \
     let s = 0; a.forEach(function (v) { s += v; }); \
     return s + a.length + a.indexOf(-1) + a.join('').length + \
     a.filter(function (v) { return v % 2; }).length + (1 in a); }";

/// `2n` code points (half astral) through `String.fromCharCode` by
/// `apply` and `String.fromCodePoint` by spread, then walked with
/// `codePointAt`.
#[cfg(target_os = "linux")]
const CHAR_CODES: &str = "function f(n) { const c = []; \
     for (let i = 0; i < n; i++) c.push(65 + i % 26, 0x1F600 + i % 50); \
     const s = String.fromCharCode.apply(null, c.filter(function (x) { return x < 0x10000; })); \
     const t = String.fromCodePoint(...c); let k = 0; \
     for (let i = 0; i < t.length; i++) { const cp = t.codePointAt(i); if (cp > 0xFFFF) i++; k += cp & 1; } \
     return s.length + t.length + k; }";

/// `2n` values through two levels of `yield*` delegation, drained with
/// `next()`, then a spread of a smaller delegating generator.
#[cfg(target_os = "linux")]
const YIELD_STAR: &str =
    "function f(n) { function* leaf(m) { for (let i = 0; i < m; i++) yield i; } \
     function* mid(m) { yield* leaf(m); yield* leaf(m); } function* top(m) { yield* mid(m); } \
     let s = 0; const g = top(n); for (let r = g.next(); !r.done; r = g.next()) s += r.value; \
     return s + [...mid(n >> 2)].length; }";
/// A string of `2n` units scanned from the end with `lastIndexOf`, one
/// match per two units, then a long needle found only at the start: each
/// call costs the distance it searches, not the length of the string.
#[cfg(target_os = "linux")]
const LAST_INDEX_SCAN: &str = "function f(n) { let s = ''; for (let i = 0; i < n; i++) s += 'ab'; \
     let c = 0; let i = s.lastIndexOf('a'); while (i > 0) { c++; i = s.lastIndexOf('a', i - 1); } \
     return c + ('needle' + s).lastIndexOf('needle'); }";

/// The engine with `source` loaded, its template index and the size.
#[cfg(target_os = "linux")]
fn loaded(source: &str, n: i32) -> (Vm, u32, i32) {
    let mut vm = Vm::new(VmOptions {
        cx: ferrojs_core::CxOptions { gc_stress: false },
        heap: ferrojs_core::HeapOptions {
            poison: false,
            verify: false,
        },
        stack_slots: 1 << 12,
        ..VmOptions::default()
    })
    .expect("a heap");
    let t = vm
        .load(&compile_function_source(source).expect("compiles"))
        .expect("loads");
    vm.init().expect("a heap");
    (vm, t, n)
}

#[cfg(target_os = "linux")]
fn concat_n() -> (Vm, u32, i32) {
    loaded(CONCAT, 1_000)
}
#[cfg(target_os = "linux")]
fn concat_2n() -> (Vm, u32, i32) {
    loaded(CONCAT, 2_000)
}
#[cfg(target_os = "linux")]
fn concat_index_n() -> (Vm, u32, i32) {
    loaded(CONCAT_INDEX, 1_000)
}
#[cfg(target_os = "linux")]
fn concat_index_2n() -> (Vm, u32, i32) {
    loaded(CONCAT_INDEX, 2_000)
}
#[cfg(target_os = "linux")]
fn index_grow_n() -> (Vm, u32, i32) {
    loaded(INDEX_GROW, 2_000)
}
#[cfg(target_os = "linux")]
fn index_grow_2n() -> (Vm, u32, i32) {
    loaded(INDEX_GROW, 4_000)
}
#[cfg(target_os = "linux")]
fn array_grow_n() -> (Vm, u32, i32) {
    loaded(ARRAY_GROW, 2_000)
}
#[cfg(target_os = "linux")]
fn array_grow_2n() -> (Vm, u32, i32) {
    loaded(ARRAY_GROW, 4_000)
}
#[cfg(target_os = "linux")]
fn spread_n() -> (Vm, u32, i32) {
    loaded(SPREAD, 1_000)
}
#[cfg(target_os = "linux")]
fn spread_2n() -> (Vm, u32, i32) {
    loaded(SPREAD, 2_000)
}
#[cfg(target_os = "linux")]
fn many_props_n() -> (Vm, u32, i32) {
    loaded(MANY_PROPS, 1_000)
}
#[cfg(target_os = "linux")]
fn many_props_2n() -> (Vm, u32, i32) {
    loaded(MANY_PROPS, 2_000)
}
#[cfg(target_os = "linux")]
fn live_set_n() -> (Vm, u32, i32) {
    loaded(LIVE_SET, 30_000)
}
#[cfg(target_os = "linux")]
fn live_set_2n() -> (Vm, u32, i32) {
    loaded(LIVE_SET, 60_000)
}

#[cfg(target_os = "linux")]
fn callbacks_n() -> (Vm, u32, i32) {
    loaded(CALLBACKS, 2_000)
}
#[cfg(target_os = "linux")]
fn callbacks_2n() -> (Vm, u32, i32) {
    loaded(CALLBACKS, 4_000)
}

#[cfg(target_os = "linux")]
fn push_pop_n() -> (Vm, u32, i32) {
    loaded(PUSH_POP, 2_000)
}
#[cfg(target_os = "linux")]
fn push_pop_2n() -> (Vm, u32, i32) {
    loaded(PUSH_POP, 4_000)
}

#[cfg(target_os = "linux")]
fn object_keys_n() -> (Vm, u32, i32) {
    loaded(OBJECT_KEYS, 1_000)
}
#[cfg(target_os = "linux")]
fn object_keys_2n() -> (Vm, u32, i32) {
    loaded(OBJECT_KEYS, 2_000)
}
#[cfg(target_os = "linux")]
fn delete_props_n() -> (Vm, u32, i32) {
    loaded(DELETE_PROPS, 1_000)
}
#[cfg(target_os = "linux")]
fn delete_props_2n() -> (Vm, u32, i32) {
    loaded(DELETE_PROPS, 2_000)
}
#[cfg(target_os = "linux")]
fn string_reads_n() -> (Vm, u32, i32) {
    loaded(STRING_READS, 1_000)
}
#[cfg(target_os = "linux")]
fn string_reads_2n() -> (Vm, u32, i32) {
    loaded(STRING_READS, 2_000)
}
#[cfg(target_os = "linux")]
fn split_join_n() -> (Vm, u32, i32) {
    loaded(SPLIT_JOIN, 1_000)
}
#[cfg(target_os = "linux")]
fn split_join_2n() -> (Vm, u32, i32) {
    loaded(SPLIT_JOIN, 2_000)
}
#[cfg(target_os = "linux")]
fn closures_n() -> (Vm, u32, i32) {
    loaded(CLOSURES, 1_000)
}
#[cfg(target_os = "linux")]
fn closures_2n() -> (Vm, u32, i32) {
    loaded(CLOSURES, 2_000)
}
#[cfg(target_os = "linux")]
fn nested_arrays_n() -> (Vm, u32, i32) {
    loaded(NESTED_ARRAYS, 1_000)
}
#[cfg(target_os = "linux")]
fn nested_arrays_2n() -> (Vm, u32, i32) {
    loaded(NESTED_ARRAYS, 2_000)
}
#[cfg(target_os = "linux")]
fn json_roundtrip_n() -> (Vm, u32, i32) {
    loaded(JSON_ROUNDTRIP, 1_000)
}
#[cfg(target_os = "linux")]
fn json_roundtrip_2n() -> (Vm, u32, i32) {
    loaded(JSON_ROUNDTRIP, 2_000)
}
#[cfg(target_os = "linux")]
fn object_copy_n() -> (Vm, u32, i32) {
    loaded(OBJECT_COPY, 1_000)
}
#[cfg(target_os = "linux")]
fn object_copy_2n() -> (Vm, u32, i32) {
    loaded(OBJECT_COPY, 2_000)
}
#[cfg(target_os = "linux")]
fn string_case_n() -> (Vm, u32, i32) {
    loaded(STRING_CASE, 1_000)
}
#[cfg(target_os = "linux")]
fn string_case_2n() -> (Vm, u32, i32) {
    loaded(STRING_CASE, 2_000)
}
#[cfg(target_os = "linux")]
fn sparse_array_n() -> (Vm, u32, i32) {
    loaded(SPARSE_ARRAY, 1_000)
}
#[cfg(target_os = "linux")]
fn sparse_array_2n() -> (Vm, u32, i32) {
    loaded(SPARSE_ARRAY, 2_000)
}
#[cfg(target_os = "linux")]
fn char_codes_n() -> (Vm, u32, i32) {
    loaded(CHAR_CODES, 1_000)
}
#[cfg(target_os = "linux")]
fn char_codes_2n() -> (Vm, u32, i32) {
    loaded(CHAR_CODES, 2_000)
}
#[cfg(target_os = "linux")]
fn yield_star_n() -> (Vm, u32, i32) {
    loaded(YIELD_STAR, 1_000)
}
#[cfg(target_os = "linux")]
fn yield_star_2n() -> (Vm, u32, i32) {
    loaded(YIELD_STAR, 2_000)
}

#[cfg(target_os = "linux")]
fn generator_iter_n() -> (Vm, u32, i32) {
    loaded(GENERATOR_ITER, 1_000)
}
#[cfg(target_os = "linux")]
fn generator_iter_2n() -> (Vm, u32, i32) {
    loaded(GENERATOR_ITER, 2_000)
}
#[cfg(target_os = "linux")]
fn class_instances_n() -> (Vm, u32, i32) {
    loaded(CLASS_INSTANCES, 1_000)
}
#[cfg(target_os = "linux")]
fn class_instances_2n() -> (Vm, u32, i32) {
    loaded(CLASS_INSTANCES, 2_000)
}
#[cfg(target_os = "linux")]
fn string_builders_n() -> (Vm, u32, i32) {
    loaded(STRING_BUILDERS, 2_000)
}
#[cfg(target_os = "linux")]
fn string_builders_2n() -> (Vm, u32, i32) {
    loaded(STRING_BUILDERS, 4_000)
}
#[cfg(target_os = "linux")]
fn template_build_n() -> (Vm, u32, i32) {
    loaded(TEMPLATE_BUILD, 1_000)
}
#[cfg(target_os = "linux")]
fn template_build_2n() -> (Vm, u32, i32) {
    loaded(TEMPLATE_BUILD, 2_000)
}
#[cfg(target_os = "linux")]
fn array_search_n() -> (Vm, u32, i32) {
    loaded(ARRAY_SEARCH, 1_000)
}
#[cfg(target_os = "linux")]
fn array_search_2n() -> (Vm, u32, i32) {
    loaded(ARRAY_SEARCH, 2_000)
}
#[cfg(target_os = "linux")]
fn arguments_apply_n() -> (Vm, u32, i32) {
    loaded(ARGUMENTS_APPLY, 1_000)
}
#[cfg(target_os = "linux")]
fn arguments_apply_2n() -> (Vm, u32, i32) {
    loaded(ARGUMENTS_APPLY, 2_000)
}
#[cfg(target_os = "linux")]
fn rest_patterns_n() -> (Vm, u32, i32) {
    loaded(REST_PATTERNS, 1_000)
}
#[cfg(target_os = "linux")]
fn rest_patterns_2n() -> (Vm, u32, i32) {
    loaded(REST_PATTERNS, 2_000)
}
#[cfg(target_os = "linux")]
fn array_moves_n() -> (Vm, u32, i32) {
    loaded(ARRAY_MOVES, 1_000)
}
#[cfg(target_os = "linux")]
fn array_moves_2n() -> (Vm, u32, i32) {
    loaded(ARRAY_MOVES, 2_000)
}
#[cfg(target_os = "linux")]
fn shift_unshift_n() -> (Vm, u32, i32) {
    loaded(SHIFT_UNSHIFT, 500)
}
#[cfg(target_os = "linux")]
fn shift_unshift_2n() -> (Vm, u32, i32) {
    loaded(SHIFT_UNSHIFT, 1_000)
}

#[cfg(target_os = "linux")]
fn last_index_scan_n() -> (Vm, u32, i32) {
    loaded(LAST_INDEX_SCAN, 1_000)
}
#[cfg(target_os = "linux")]
fn last_index_scan_2n() -> (Vm, u32, i32) {
    loaded(LAST_INDEX_SCAN, 2_000)
}

#[cfg(target_os = "linux")]
fn promise_chain_n() -> (Vm, u32, i32) {
    loaded(PROMISE_CHAIN, 300)
}
#[cfg(target_os = "linux")]
fn promise_chain_2n() -> (Vm, u32, i32) {
    loaded(PROMISE_CHAIN, 600)
}

#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::concat_n(setup = concat_n)]
#[bench::concat_2n(setup = concat_2n)]
#[bench::concat_index_n(setup = concat_index_n)]
#[bench::concat_index_2n(setup = concat_index_2n)]
#[bench::index_grow_n(setup = index_grow_n)]
#[bench::index_grow_2n(setup = index_grow_2n)]
#[bench::array_grow_n(setup = array_grow_n)]
#[bench::array_grow_2n(setup = array_grow_2n)]
#[bench::spread_n(setup = spread_n)]
#[bench::spread_2n(setup = spread_2n)]
#[bench::callbacks_n(setup = callbacks_n)]
#[bench::callbacks_2n(setup = callbacks_2n)]
#[bench::push_pop_n(setup = push_pop_n)]
#[bench::push_pop_2n(setup = push_pop_2n)]
#[bench::many_props_n(setup = many_props_n)]
#[bench::many_props_2n(setup = many_props_2n)]
#[bench::live_set_n(setup = live_set_n)]
#[bench::live_set_2n(setup = live_set_2n)]
#[bench::object_keys_n(setup = object_keys_n)]
#[bench::object_keys_2n(setup = object_keys_2n)]
#[bench::delete_props_n(setup = delete_props_n)]
#[bench::delete_props_2n(setup = delete_props_2n)]
#[bench::string_reads_n(setup = string_reads_n)]
#[bench::string_reads_2n(setup = string_reads_2n)]
#[bench::split_join_n(setup = split_join_n)]
#[bench::split_join_2n(setup = split_join_2n)]
#[bench::closures_n(setup = closures_n)]
#[bench::closures_2n(setup = closures_2n)]
#[bench::nested_arrays_n(setup = nested_arrays_n)]
#[bench::nested_arrays_2n(setup = nested_arrays_2n)]
#[bench::json_roundtrip_n(setup = json_roundtrip_n)]
#[bench::json_roundtrip_2n(setup = json_roundtrip_2n)]
#[bench::generator_iter_n(setup = generator_iter_n)]
#[bench::generator_iter_2n(setup = generator_iter_2n)]
#[bench::class_instances_n(setup = class_instances_n)]
#[bench::class_instances_2n(setup = class_instances_2n)]
#[bench::string_builders_n(setup = string_builders_n)]
#[bench::string_builders_2n(setup = string_builders_2n)]
#[bench::template_build_n(setup = template_build_n)]
#[bench::template_build_2n(setup = template_build_2n)]
#[bench::array_search_n(setup = array_search_n)]
#[bench::array_search_2n(setup = array_search_2n)]
#[bench::arguments_apply_n(setup = arguments_apply_n)]
#[bench::arguments_apply_2n(setup = arguments_apply_2n)]
#[bench::rest_patterns_n(setup = rest_patterns_n)]
#[bench::rest_patterns_2n(setup = rest_patterns_2n)]
#[bench::array_moves_n(setup = array_moves_n)]
#[bench::array_moves_2n(setup = array_moves_2n)]
#[bench::shift_unshift_n(setup = shift_unshift_n)]
#[bench::shift_unshift_2n(setup = shift_unshift_2n)]
#[bench::object_copy_n(setup = object_copy_n)]
#[bench::object_copy_2n(setup = object_copy_2n)]
#[bench::string_case_n(setup = string_case_n)]
#[bench::string_case_2n(setup = string_case_2n)]
#[bench::sparse_array_n(setup = sparse_array_n)]
#[bench::sparse_array_2n(setup = sparse_array_2n)]
#[bench::char_codes_n(setup = char_codes_n)]
#[bench::char_codes_2n(setup = char_codes_2n)]
#[bench::yield_star_n(setup = yield_star_n)]
#[bench::yield_star_2n(setup = yield_star_2n)]
#[bench::last_index_scan_n(setup = last_index_scan_n)]
#[bench::last_index_scan_2n(setup = last_index_scan_2n)]
fn run(setup: (Vm, u32, i32)) -> Outcome {
    work(black_box(setup))
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn work((mut vm, t, n): (Vm, u32, i32)) -> Outcome {
    let out = vm.call_template(t, Value::UNDEFINED, &[Value::from_i32(n)]);
    assert!(matches!(out, Outcome::Returned(_)), "the workload threw");
    out
}

// The workload, then the jobs it queued.
#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::promise_chain_n(setup = promise_chain_n)]
#[bench::promise_chain_2n(setup = promise_chain_2n)]
fn jobs(setup: (Vm, u32, i32)) -> Outcome {
    work_and_jobs(black_box(setup))
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn work_and_jobs((mut vm, t, n): (Vm, u32, i32)) -> Outcome {
    let out = vm.call_template(t, Value::UNDEFINED, &[Value::from_i32(n)]);
    assert!(matches!(out, Outcome::Returned(_)), "the workload threw");
    let out = vm.run_jobs();
    assert!(matches!(out, Outcome::Returned(_)), "a job threw");
    out
}

#[cfg(target_os = "linux")]
library_benchmark_group!(name = scaling, benchmarks = [run, jobs]);

#[cfg(target_os = "linux")]
main!(library_benchmark_groups = scaling);

#[cfg(not(target_os = "linux"))]
fn main() {}
