//! String comparison in the interpreter (side task string-compare):
//! `===`, `==` and the relational operators on long strings that aren't
//! atoms, which compare by contents. Before this benchmark existed each
//! comparison copied both strings' code units into new vectors; now flat
//! strings (and flattened ropes) are compared in place.
//!
//! Linux-only like the other benchmarks: every item is behind
//! `cfg(target_os = "linux")`, and other platforms get an empty `main`.

#[cfg(target_os = "linux")]
use std::hint::black_box;

#[cfg(target_os = "linux")]
use ferrojs_compiler::{compile_function_source, CompiledFunction};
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
    vm.init().expect("a heap");
    (vm, t)
}

/// 500 rounds of `===`, `==`, `<` and `>=` on two equal 80-unit Latin-1
/// strings built by appending (ropes, flattened by the first `<`).
#[cfg(target_os = "linux")]
fn equal_latin1() -> (Vm, u32) {
    loaded(
        &compile_function_source(
            "function f(n) { let a = ''; let b = ''; \
             for (let i = 0; i < 40; i++) { a += 'ab'; b += 'ab'; } \
             let c = 0; \
             for (let i = 0; i < n; i++) { \
               if (a < b) c--; if (a === b) c++; if (a == b) c++; if (a >= b) c++; } \
             return c; }",
        )
        .expect("compiles"),
    )
}

/// 500 rounds of the same on 80-unit strings with two-byte units that
/// differ in their last unit.
#[cfg(target_os = "linux")]
fn differ_two_byte() -> (Vm, u32) {
    loaded(
        &compile_function_source(
            "function f(n) { let a = ''; \
             for (let i = 0; i < 40; i++) a += '\\u4e2d' + 'x'; \
             const b = a + 'a'; const d = a + 'b'; \
             let c = 0; \
             for (let i = 0; i < n; i++) { \
               if (b < d) c++; if (b === d) c--; if (b == d) c--; if (b >= d) c--; } \
             return c; }",
        )
        .expect("compiles"),
    )
}

#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::equal_latin1(setup = equal_latin1)]
#[bench::differ_two_byte(setup = differ_two_byte)]
fn compare(setup: (Vm, u32)) -> Outcome {
    work(black_box(setup))
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn work((mut vm, t): (Vm, u32)) -> Outcome {
    vm.call_template(t, Value::UNDEFINED, &[Value::from_i32(500)])
}

#[cfg(target_os = "linux")]
library_benchmark_group!(name = strings, benchmarks = [compare]);

#[cfg(target_os = "linux")]
main!(library_benchmark_groups = strings);

#[cfg(not(target_os = "linux"))]
fn main() {}
