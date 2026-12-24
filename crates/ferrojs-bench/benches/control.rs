//! Control flow and closures (side task, D-125): exceptions, `finally`,
//! closure creation, upvalue access, recursion and unwinding through
//! several frames. None of these had a benchmark: `interp` covers plain
//! calls, globals and property access, and `scaling` covers strings,
//! elements, shapes and the GC.
//!
//! Every workload is one compiled strict function `f(n)`; the setup
//! (compiling, loading, `Vm::init`) is outside the measured part. The
//! `_n`/`_2n` pairs are scaling workloads (task 1.16, D-066): `benchcheck`
//! fails when the 2N count is more than `MAX_RATIO` times the N count, so
//! a throw whose cost grows with the number of earlier throws, or an
//! unwind that is quadratic in the stack depth, fails the gate.
//!
//! Linux-only like the other benchmarks: every item is behind
//! `cfg(target_os = "linux")`, and other platforms get an empty `main`.

#[cfg(target_os = "linux")]
use std::hint::black_box;

#[cfg(target_os = "linux")]
use ferrojs_bench::control::{workload, STACK_SLOTS};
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

/// The engine with workload `id` loaded (sources and sizes are in
/// `ferrojs_bench::control`), its template index and the argument.
#[cfg(target_os = "linux")]
fn loaded(id: &str) -> (Vm, u32, i32) {
    let w = workload(id);
    let mut vm = Vm::new(VmOptions {
        cx: ferrojs_core::CxOptions { gc_stress: false },
        heap: ferrojs_core::HeapOptions {
            poison: false,
            verify: false,
        },
        stack_slots: STACK_SLOTS,
        ..VmOptions::default()
    })
    .expect("a heap");
    let t = vm
        .load(&compile_function_source(w.source).expect("compiles"))
        .expect("loads");
    vm.init().expect("a heap");
    (vm, t, w.n)
}

#[cfg(target_os = "linux")]
fn throw_catch_n() -> (Vm, u32, i32) {
    loaded("throw_catch_n")
}
#[cfg(target_os = "linux")]
fn throw_catch_2n() -> (Vm, u32, i32) {
    loaded("throw_catch_2n")
}
#[cfg(target_os = "linux")]
fn throw_value() -> (Vm, u32, i32) {
    loaded("throw_value")
}
#[cfg(target_os = "linux")]
fn finally() -> (Vm, u32, i32) {
    loaded("finally")
}
#[cfg(target_os = "linux")]
fn closures() -> (Vm, u32, i32) {
    loaded("closures")
}
#[cfg(target_os = "linux")]
fn upvalues() -> (Vm, u32, i32) {
    loaded("upvalues")
}
#[cfg(target_os = "linux")]
fn recursion() -> (Vm, u32, i32) {
    loaded("recursion")
}
#[cfg(target_os = "linux")]
fn unwind() -> (Vm, u32, i32) {
    loaded("unwind")
}
#[cfg(target_os = "linux")]
fn deep_unwind_n() -> (Vm, u32, i32) {
    loaded("deep_unwind_n")
}
#[cfg(target_os = "linux")]
fn deep_unwind_2n() -> (Vm, u32, i32) {
    loaded("deep_unwind_2n")
}

#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::throw_catch_n(setup = throw_catch_n)]
#[bench::throw_catch_2n(setup = throw_catch_2n)]
#[bench::throw_value(setup = throw_value)]
#[bench::finally(setup = finally)]
#[bench::closures(setup = closures)]
#[bench::upvalues(setup = upvalues)]
#[bench::recursion(setup = recursion)]
#[bench::unwind(setup = unwind)]
#[bench::deep_unwind_n(setup = deep_unwind_n)]
#[bench::deep_unwind_2n(setup = deep_unwind_2n)]
fn run(setup: (Vm, u32, i32)) -> Outcome {
    work(black_box(setup))
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn work((mut vm, t, n): (Vm, u32, i32)) -> Outcome {
    vm.call_template(t, Value::UNDEFINED, &[Value::from_i32(n)])
}

#[cfg(target_os = "linux")]
library_benchmark_group!(name = control, benchmarks = [run]);

#[cfg(target_os = "linux")]
main!(library_benchmark_groups = control);

#[cfg(not(target_os = "linux"))]
fn main() {}
