//! The interpreter (task 1.7b, D-047): a compiled loop with a call per
//! iteration, run on the real frame stack. Dispatch cost must not grow
//! with the number of ops (D-036, D-052: `tools/dispatch-flat.sh` runs these
//! again with 150 extra ops and fails if any moves by more than 1%). Task
//! 1.7c (D-050) adds a script loop on global variables with string
//! concatenation; task 1.7e (D-053) a loop of property reads and writes;
//! task 1.12d (D-095) calls that make a mapped arguments object.
//!
//! Linux-only like the other benchmarks: every item is behind
//! `cfg(target_os = "linux")`, and other platforms get an empty `main`.

#[cfg(target_os = "linux")]
use std::hint::black_box;

#[cfg(target_os = "linux")]
use ferrojs_compiler::{compile_function_source, compile_script_source, CompiledFunction};
#[cfg(target_os = "linux")]
use ferrojs_value::Value;
#[cfg(target_os = "linux")]
use ferrojs_vm::interp::Outcome;
#[cfg(target_os = "linux")]
use ferrojs_vm::{Vm, VmOptions};
#[cfg(target_os = "linux")]
use gungraun::prelude::*;

/// The engine with `f` loaded, and its template index.
#[cfg(target_os = "linux")]
fn loaded(f: &CompiledFunction) -> (Vm, u32) {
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
    let t = vm.load(f).expect("loads");
    // The one-time setup (intrinsics, built-in globals) isn't part of
    // what these benchmarks measure (D-064).
    vm.init().expect("a heap");
    (vm, t)
}

#[cfg(target_os = "linux")]
fn loop_with_calls() -> (Vm, u32) {
    loaded(
        &compile_function_source(
            "function f(n) { function sq(x) { return x * x; } \
             let s = 0; for (let i = 0; i < n; i++) s += sq(i) % 7; return s; }",
        )
        .expect("compiles"),
    )
}

/// A script: 200 iterations over global `var`s and a global `let`, each
/// with a string concatenation (the argument is ignored).
#[cfg(target_os = "linux")]
fn global_strings() -> (Vm, u32) {
    loaded(
        &compile_script_source(
            "var s = '', n = 0; let k = 3; \
             for (var i = 0; i < 200; i++) { n = n + i * k; s = s + 'x'; }",
        )
        .expect("compiles"),
    )
}

/// A function: 1,000 iterations of named and keyed property reads and
/// writes on a small object, plus a method call.
#[cfg(target_os = "linux")]
fn properties() -> (Vm, u32) {
    loaded(
        &compile_function_source(
            "function f(n) { 'use strict'; \
             const o = { x: 0, y: 1, k: { v: 2 }, m() { return this.y; } }; \
             for (let i = 0; i < n; i++) { o.x = o.x + o.k.v; o['y'] += i % 3; o[i % 8] = i; } \
             return o.x + o.m() + o[3]; }",
        )
        .expect("compiles"),
    )
}

/// A function: 1,000 iterations of a getter read and a setter write
/// (task 1.8e): each an accessor call from a property op.
#[cfg(target_os = "linux")]
fn accessors() -> (Vm, u32) {
    loaded(
        &compile_function_source(
            "function f(n) { 'use strict'; \
             const o = { v: 0, get x() { return this.v; }, set x(a) { this.v = a; } }; \
             for (let i = 0; i < n; i++) { o.x = o.x + 1; } \
             return o.x; }",
        )
        .expect("compiles"),
    )
}

/// A function: 1,000 calls of a sloppy function that makes a mapped
/// arguments object, writes a mapped parameter and reads elements and
/// `length` (task 1.12d).
#[cfg(target_os = "linux")]
fn arguments() -> (Vm, u32) {
    loaded(
        &compile_function_source(
            "function f(n) { function g(a, b) { a = a + arguments[1]; return a + arguments.length; } \
             let s = 0; for (let i = 0; i < n; i++) s += g(i, 2, 3) % 7; return s; }",
        )
        .expect("compiles"),
    )
}

/// A function: 1,000 iterations of an array literal, a spread call and a
/// rest parameter (task 1.12b).
#[cfg(target_os = "linux")]
fn arrays() -> (Vm, u32) {
    loaded(
        &compile_function_source(
            "function f(n) { 'use strict'; \
             function g(a, ...r) { return a + r[0] + r.length; } \
             let s = 0; for (let i = 0; i < n; i++) { const a = [i, 1, 2]; s += g(...a); } \
             return s; }",
        )
        .expect("compiles"),
    )
}

/// A function: 1,000 iterations of an array pattern (the iterator
/// protocol), an object pattern with a default and a swap (task 1.12c).
#[cfg(target_os = "linux")]
fn destructuring() -> (Vm, u32) {
    loaded(
        &compile_function_source(
            "function f(n) { 'use strict'; let s = 0, p = 1, q = 2; \
             for (let i = 0; i < n; i++) { const [a, b] = [i, 1]; const { x, y = 2 } = { x: a }; \
             [p, q] = [q, p]; s += a + b + x + y + p; } return s; }",
        )
        .expect("compiles"),
    )
}

/// A function: a generator yielding 1,000 values, drained with `next`
/// (each a suspension, a resume and an iterator result), half of them
/// through `yield*` (task 1.12f).
#[cfg(target_os = "linux")]
fn generators() -> (Vm, u32) {
    loaded(
        &compile_function_source(
            "function f(n) { 'use strict'; \
             function* inner(k) { for (let i = 0; i < k; i++) yield i; } \
             function* g(k) { for (let i = 0; i < k; i++) yield i; yield* inner(k); } \
             let s = 0, r; const it = g(n / 2); \
             while (!(r = it.next()).done) s += r.value; return s; }",
        )
        .expect("compiles"),
    )
}

/// A function: 1,000 async calls, each running to its first `await`
/// (the promise, the frame object, the await reactions and a queued job,
/// which the benchmark doesn't run; task 1.12g).
#[cfg(target_os = "linux")]
fn async_calls() -> (Vm, u32) {
    loaded(
        &compile_function_source(
            "function f(n) { 'use strict'; \
             async function a(x) { const y = await x; return y; } \
             let s = 0; for (let i = 0; i < n; i++) { a(i); s += i; } return s; }",
        )
        .expect("compiles"),
    )
}

// loop_with_calls: 1,000 iterations, each with a call and a return.
#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::loop_with_calls(setup = loop_with_calls)]
#[bench::global_strings(setup = global_strings)]
#[bench::properties(setup = properties)]
#[bench::accessors(setup = accessors)]
#[bench::arguments(setup = arguments)]
#[bench::arrays(setup = arrays)]
#[bench::destructuring(setup = destructuring)]
#[bench::generators(setup = generators)]
#[bench::async_calls(setup = async_calls)]
fn run(setup: (Vm, u32)) -> Outcome {
    work(black_box(setup))
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn work((mut vm, t): (Vm, u32)) -> Outcome {
    vm.call_template(t, Value::UNDEFINED, &[Value::from_i32(1000)])
}

#[cfg(target_os = "linux")]
library_benchmark_group!(name = interp, benchmarks = [run]);

#[cfg(target_os = "linux")]
main!(library_benchmark_groups = interp);

#[cfg(not(target_os = "linux"))]
fn main() {}
