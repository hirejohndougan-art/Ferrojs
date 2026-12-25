//! The interpreter (task 1.7b, D-047): a compiled loop with a call per
//! iteration, run on the real frame stack. Dispatch cost must not grow
//! with the number of ops (D-036, D-052: `tools/dispatch-flat.sh` runs these
//! again with 150 extra ops and fails if any moves by more than 1%). Task
//! 1.7c (D-050) adds a script loop on global variables with string
//! concatenation; task 1.7e (D-053) a loop of property reads and writes;
//! task 1.12d (D-095) calls that make a mapped arguments object; later
//! benchmarks follow the Phase 1 tasks (1.12b–1.12g), down to class
//! construction and `super` calls (task 1.12e). The sources live in
//! `ferrojs_bench::interp`, whose test checks each against Node.js.
//!
//! Linux-only like the other benchmarks: every item is behind
//! `cfg(target_os = "linux")`, and other platforms get an empty `main`.

#[cfg(target_os = "linux")]
use std::hint::black_box;

#[cfg(target_os = "linux")]
use ferrojs_bench::interp::{self, Kind, N};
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

/// The engine with workload `id` (its source and checked result live in
/// `ferrojs_bench::interp`) loaded, and its template index.
#[cfg(target_os = "linux")]
fn workload(id: &str) -> (Vm, u32) {
    let w = interp::workload(id);
    let f = match w.kind {
        Kind::Function => compile_function_source(w.source),
        Kind::Script => compile_script_source(w.source),
    };
    loaded(&f.expect("compiles"))
}

#[cfg(target_os = "linux")]
fn loop_with_calls() -> (Vm, u32) {
    workload("loop_with_calls")
}

#[cfg(target_os = "linux")]
fn global_strings() -> (Vm, u32) {
    workload("global_strings")
}

#[cfg(target_os = "linux")]
fn properties() -> (Vm, u32) {
    workload("properties")
}

#[cfg(target_os = "linux")]
fn accessors() -> (Vm, u32) {
    workload("accessors")
}

#[cfg(target_os = "linux")]
fn arguments() -> (Vm, u32) {
    workload("arguments")
}

#[cfg(target_os = "linux")]
fn arrays() -> (Vm, u32) {
    workload("arrays")
}

#[cfg(target_os = "linux")]
fn destructuring() -> (Vm, u32) {
    workload("destructuring")
}

#[cfg(target_os = "linux")]
fn generators() -> (Vm, u32) {
    workload("generators")
}

#[cfg(target_os = "linux")]
fn async_calls() -> (Vm, u32) {
    workload("async_calls")
}

#[cfg(target_os = "linux")]
fn classes() -> (Vm, u32) {
    workload("classes")
}

// Each workload: `f(N)`, or the whole script (which ignores the argument).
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
#[bench::classes(setup = classes)]
fn run(setup: (Vm, u32)) -> Outcome {
    work(black_box(setup))
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn work((mut vm, t): (Vm, u32)) -> Outcome {
    vm.call_template(t, Value::UNDEFINED, &[Value::from_i32(N)])
}

#[cfg(target_os = "linux")]
library_benchmark_group!(name = interp, benchmarks = [run]);

#[cfg(target_os = "linux")]
main!(library_benchmark_groups = interp);

#[cfg(not(target_os = "linux"))]
fn main() {}
