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
#[bench::many_props_n(setup = many_props_n)]
#[bench::many_props_2n(setup = many_props_2n)]
#[bench::live_set_n(setup = live_set_n)]
#[bench::live_set_2n(setup = live_set_2n)]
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
