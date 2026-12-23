//! The `Math` object (task 1.13h, D-120): `Math.random` goes through the
//! host hook, the functions Node 22 lacks (`f16round`), property
//! attributes, and what fails cleanly until later tasks.

use ferrojs_compiler::compile_script_source;
use ferrojs_core::gc::CxOptions;
use ferrojs_core::heap::HeapOptions;
use ferrojs_value::Value;
use ferrojs_vm::host::{DeterministicHost, Host, JobId};
use ferrojs_vm::interp::Outcome;
use ferrojs_vm::{Vm, VmOptions};

fn options(stress: bool) -> VmOptions {
    VmOptions {
        heap_size: 64 * ferrojs_core::cage::CHUNK_SIZE as u64,
        heap: HeapOptions {
            poison: true,
            verify: true,
        },
        cx: CxOptions { gc_stress: stress },
        stack_slots: 1 << 16,
    }
}

/// Runs `src` and returns the global `result` as a string, or "threw".
fn run(vm: &mut Vm, src: &str) -> String {
    let f = compile_script_source(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    match vm.run_script(&f).expect("loads") {
        Outcome::Returned(_) => {}
        Outcome::Threw(v, _) => {
            return match vm.error_summary(v) {
                Some((name, _)) => format!("threw {name}"),
                None => "threw".into(),
            };
        }
        o => panic!("{src}: {o:?}"),
    }
    let v = vm.global("result").expect("result is set");
    match vm.string_units(v) {
        Some(u) => String::from_utf16(&u).unwrap(),
        None => format!("{:?}", v.as_number()),
    }
}

/// A host whose random numbers are a fixed sequence.
struct Fixed(Vec<f64>);

impl Host for Fixed {
    fn random(&mut self) -> f64 {
        self.0.remove(0)
    }
    fn now(&mut self) -> f64 {
        0.0
    }
    fn monotonic_now(&mut self) -> f64 {
        0.0
    }
    fn enqueue_job(&mut self, _: JobId) {}
    fn next_job(&mut self) -> Option<JobId> {
        None
    }
}

#[test]
fn random_comes_from_the_host() {
    for stress in [false, true] {
        let host = Fixed(vec![0.25, 0.0, 0.9999999999999999]);
        let mut vm = Vm::with_host(options(stress), Box::new(host)).unwrap();
        let out = run(
            &mut vm,
            "var result = Math.random() + ' ' + Math.random() + ' ' + Math.random();",
        );
        assert_eq!(out, "0.25 0 0.9999999999999999");
    }
    // The same seed gives the same numbers.
    let seq = |seed| {
        let mut vm = Vm::with_host(
            options(false),
            Box::new(DeterministicHost::new(seed, 0.0, 1.0)),
        )
        .unwrap();
        run(&mut vm, "var result = Math.random() + ',' + Math.random();")
    };
    assert_eq!(seq(7), seq(7));
    assert_ne!(seq(7), seq(8));
}

#[test]
fn f16round_rounds_to_binary16() {
    let mut vm = Vm::new(options(true)).unwrap();
    let out = run(
        &mut vm,
        "var result = Math.f16round(1.337) + ' ' + Math.f16round(65520) + ' ' + \
         Math.f16round(65519) + ' ' + Math.f16round(5e-8) + ' ' + \
         (1 / Math.f16round(-1e-9)) + ' ' + Math.f16round(NaN) + ' ' + \
         Math.f16round('0.1') + ' ' + Math.f16round.length;",
    );
    assert_eq!(
        out,
        "1.3369140625 Infinity 65504 5.960464477539063e-8 -Infinity NaN 0.0999755859375 1"
    );
}

#[test]
fn math_properties_have_the_spec_attributes() {
    let mut vm = Vm::new(options(false)).unwrap();
    // Constants are read-only and permanent; functions are writable and
    // configurable. (Enumerability needs for-in or `Object.keys`; Test262's
    // prop-desc tests check it once those exist.)
    let out = run(
        &mut vm,
        "Math.PI = 1; var d = delete Math.E; \
         Math.abs = 5; var abs = Math.abs; var dm = delete Math.max; \
         var result = (Math.PI === 3.141592653589793) + ' ' + d + ' ' + \
         abs + ' ' + dm + ' ' + typeof Math.max + ' ' + typeof Math.min;",
    );
    assert_eq!(out, "true false 5 true undefined function");
    // Strict code throws on writing a constant.
    let out = run(&mut vm, "'use strict'; Math.PI = 1; var result = 'no';");
    assert_eq!(out, "threw TypeError");
    // The global `Math` is writable.
    let out = run(&mut vm, "Math = 1; var result = '' + Math;");
    assert_eq!(out, "1");
}

#[test]
fn math_functions_are_not_constructors() {
    let mut vm = Vm::new(options(false)).unwrap();
    assert_eq!(run(&mut vm, "new Math.max();"), "threw TypeError");
    assert_eq!(run(&mut vm, "Math();"), "threw TypeError");
    assert_eq!(run(&mut vm, "new Math();"), "threw TypeError");
}

#[test]
fn object_arguments_fail_cleanly_until_to_primitive() {
    // ToNumber of an object needs ToPrimitive (1.13d): a throw of
    // `undefined`, not a wrong answer.
    let mut vm = Vm::new(options(false)).unwrap();
    let f = compile_script_source("Math.abs({});").unwrap();
    match vm.run_script(&f).expect("loads") {
        Outcome::Threw(v, None) => assert_eq!(v, Value::UNDEFINED),
        o => panic!("{o:?}"),
    }
    // Arguments are converted in order: an earlier string is fine, a
    // later object still fails.
    let f = compile_script_source("Math.max('1', {});").unwrap();
    assert!(matches!(
        vm.run_script(&f).expect("loads"),
        Outcome::Threw(_, None)
    ));
}
