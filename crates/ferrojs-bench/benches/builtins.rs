//! Built-in library functions (side task, D-136): `JSON.stringify` and
//! `JSON.parse`, `Array.prototype.sort` with and without a comparator,
//! `String.prototype` methods, `Object` reflection, `Math` and number
//! formatting, and the element moves of `shift`, `unshift` and `splice`.
//! The sources, sizes and expected results are in
//! `ferrojs_bench::builtins`, where a unit test checks each against
//! Node.js.
//!
//! Every workload is one compiled strict function `f(n)`; the setup
//! (compiling, loading, `Vm::init`) is outside the measured part. The
//! `_n`/`_2n` pairs are scaling workloads (task 1.16, D-066).
//!
//! Linux-only like the other benchmarks: every item is behind
//! `cfg(target_os = "linux")`, and other platforms get an empty `main`.

#[cfg(target_os = "linux")]
use std::hint::black_box;

#[cfg(target_os = "linux")]
use ferrojs_bench::builtins::{workload, STACK_SLOTS};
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
/// `ferrojs_bench::builtins`), its template index and the argument.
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
fn json_stringify_n() -> (Vm, u32, i32) {
    loaded("json_stringify_n")
}
#[cfg(target_os = "linux")]
fn json_stringify_2n() -> (Vm, u32, i32) {
    loaded("json_stringify_2n")
}
#[cfg(target_os = "linux")]
fn json_parse_n() -> (Vm, u32, i32) {
    loaded("json_parse_n")
}
#[cfg(target_os = "linux")]
fn json_parse_2n() -> (Vm, u32, i32) {
    loaded("json_parse_2n")
}
#[cfg(target_os = "linux")]
fn sort_compare() -> (Vm, u32, i32) {
    loaded("sort_compare")
}
#[cfg(target_os = "linux")]
fn sort_default() -> (Vm, u32, i32) {
    loaded("sort_default")
}
#[cfg(target_os = "linux")]
fn string_methods() -> (Vm, u32, i32) {
    loaded("string_methods")
}
#[cfg(target_os = "linux")]
fn object_reflect() -> (Vm, u32, i32) {
    loaded("object_reflect")
}
#[cfg(target_os = "linux")]
fn math() -> (Vm, u32, i32) {
    loaded("math")
}
#[cfg(target_os = "linux")]
fn number_format() -> (Vm, u32, i32) {
    loaded("number_format")
}

#[cfg(target_os = "linux")]
fn array_moves() -> (Vm, u32, i32) {
    loaded("array_moves")
}

#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::json_stringify_n(setup = json_stringify_n)]
#[bench::json_stringify_2n(setup = json_stringify_2n)]
#[bench::json_parse_n(setup = json_parse_n)]
#[bench::json_parse_2n(setup = json_parse_2n)]
#[bench::sort_compare(setup = sort_compare)]
#[bench::sort_default(setup = sort_default)]
#[bench::string_methods(setup = string_methods)]
#[bench::object_reflect(setup = object_reflect)]
#[bench::math(setup = math)]
#[bench::number_format(setup = number_format)]
#[bench::array_moves(setup = array_moves)]
fn run(setup: (Vm, u32, i32)) -> Outcome {
    work(black_box(setup))
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn work((mut vm, t, n): (Vm, u32, i32)) -> Outcome {
    vm.call_template(t, Value::UNDEFINED, &[Value::from_i32(n)])
}

#[cfg(target_os = "linux")]
library_benchmark_group!(name = builtins, benchmarks = [run]);

#[cfg(target_os = "linux")]
main!(library_benchmark_groups = builtins);

#[cfg(not(target_os = "linux"))]
fn main() {}
