//! Primitive wrappers, conversions, Boolean and Number (task 1.13d,
//! D-074, D-075), checked against Node.js.

// The shared case file has more cases than this file runs.
#![allow(dead_code)]

use ferrojs_bytecode::ErrorKind;
use ferrojs_compiler::compile_script_source;
use ferrojs_core::gc::CxOptions;
use ferrojs_core::heap::HeapOptions;
use ferrojs_value::{Kind, Value};
use ferrojs_vm::interp::Outcome;
use ferrojs_vm::{Vm, VmOptions};

include!("../../ferrojs-compiler/tests/common/script_cases.rs");

fn vm(stress: bool) -> Vm {
    Vm::new(VmOptions {
        heap_size: 64 * ferrojs_core::cage::CHUNK_SIZE as u64,
        heap: HeapOptions {
            poison: true,
            verify: true,
        },
        cx: CxOptions { gc_stress: stress },
        stack_slots: 1 << 16,
    })
    .unwrap()
}

/// The same rendering as the Node.js side of the harness.
fn show(vm: &Vm, v: Value) -> String {
    if let Some(units) = vm.string_units(v) {
        let units: Vec<String> = units.iter().map(|u| format!("{u:x}")).collect();
        return format!("s:{}", units.join(","));
    }
    match v.kind() {
        Kind::Undefined => "undefined".into(),
        Kind::Null => "null".into(),
        Kind::Bool(b) => b.to_string(),
        Kind::Object(_) => "function".into(),
        _ => match v.as_number() {
            Some(d) if d.is_nan() => "NaN".into(),
            Some(d) => format!("n:{:016x}", d.to_bits()),
            None => format!("{v:?}"),
        },
    }
}

/// Runs each script in order on one VM, then reports `result`.
fn run_scripts(vm: &mut Vm, sources: &[&str]) -> String {
    for src in sources {
        let f = compile_script_source(src).unwrap_or_else(|e| panic!("{src}: {e}"));
        let base = vm.stack_top();
        let out = vm.run_script(&f).expect("loads");
        assert_eq!(vm.stack_top(), base, "the stack unwinds after a run");
        match out {
            Outcome::Returned(_) => {}
            Outcome::Threw(v, e) => {
                return match e {
                    Some(
                        ErrorKind::UninitializedBinding
                        | ErrorKind::UnresolvableReference
                        | ErrorKind::InvalidAssignmentTarget
                        | ErrorKind::ThisAlreadyBound,
                    ) => "throw:ReferenceError".into(),
                    Some(
                        ErrorKind::ConstAssignment
                        | ErrorKind::NotCallable
                        | ErrorKind::NullishBase
                        | ErrorKind::NotAnObject
                        | ErrorKind::PropertyRefused
                        | ErrorKind::HostResult
                        | ErrorKind::NotAConstructor
                        | ErrorKind::BadInstanceOf
                        | ErrorKind::RestrictedProperty
                        | ErrorKind::NotIterable
                        | ErrorKind::ClassConstructorCall
                        | ErrorKind::BadHeritage
                        | ErrorKind::DerivedReturn,
                    ) => "throw:TypeError".into(),
                    Some(ErrorKind::GlobalRedeclaration) => "throw:SyntaxError".into(),
                    Some(ErrorKind::StackOverflow) => "throw:RangeError".into(),
                    // A thrown error object: its name, as the Node side
                    // prints it.
                    None => match vm.error_summary(v) {
                        Some((name, _)) => format!("throw:{name}"),
                        None => format!("throw:{}", show(vm, v)),
                    },
                };
            }
            other => return format!("{other:?}"),
        }
    }
    match vm.global("result") {
        Some(v) => show(vm, v),
        None => "no result".into(),
    }
}

fn match_node(cases: &[&[&str]]) {
    let Some(expected) = node_results(cases) else {
        eprintln!("node is not on the PATH; skipping the Node comparison");
        return;
    };
    assert_eq!(expected.len(), cases.len());
    for stress in [false, true] {
        for (case, want) in cases.iter().zip(&expected) {
            let got = run_scripts(&mut vm(stress), case);
            assert_eq!(&got, want, "{case:?} (gc stress: {stress})");
        }
    }
}

/// Each case leaves a string in `result`; run with and without GC
/// stress.
const PRIMITIVE_CASES: &[&[&str]] = &[
    &["var b = new Boolean(false); var result = typeof b + b.valueOf() + String(b) + (b ? 'T' : 'F') + Boolean('') + Boolean('0');"],
    &["var n = new Number(42); var result = typeof n + (n + 1) + (n * 2) + String(n) + (n == 42) + (n === 42);"],
    &["var result = '' + Number(' 12 ') + Number('0x1f') + Number('') + Number('1e3') + Number(null) + Number(undefined) + Number(true) + Number('abc');"],
    &["var result = '' + parseInt('42px') + parseInt('0x1f') + parseInt('z', 36) + parseInt(' -08') + parseFloat('3.25x') + parseFloat('.5') + (Number.parseFloat === parseFloat);"],
    &["var result = (255).toString(16) + (255).toString(2) + (0.1).toString(3) + (-255).toString(36) + (1e21).toString(7);"],
    &["var result = (1.005).toFixed(2) + (2.5).toFixed(0) + (0.1).toFixed(20) + (1e21).toFixed(2) + (-0).toFixed(1) + (123.456).toFixed(5);"],
    &["var result = (123456).toExponential(2) + (0.00015).toExponential() + (5).toExponential(0) + (1.45).toExponential(1) + NaN.toExponential(2) + (-Infinity).toExponential();"],
    &["var result = (123.456).toPrecision(4) + (0.000123).toPrecision(2) + (123456).toPrecision(2) + (1).toPrecision() + (1e21).toPrecision(3) + (0).toPrecision(1);"],
    &["var result; try { (1).toFixed(101); } catch (e) { result = e.name; }"],
    &["var result; try { (1).toString(37); } catch (e) { result = e.name; }"],
    &["var w = Object('ab'); var d = Object.getOwnPropertyDescriptor(w, 1); var result = typeof w + w.length + w[0] + w[1] + Object.keys(w).length + d.value + d.writable + d.enumerable + d.configurable + (w + 'c');"],
    &["var s = new String('xyz'); s.extra = 1; var result = typeof s + s.length + String(s) + Object.keys(s).length + Object.getOwnPropertyNames(s).length;"],
    &["var v = { valueOf: function () { return 10; }, toString: function () { return 'str'; } }; var result = '' + (v + 1) + (v * 2) + (v > 5) + ('x' + v) + `${v}` + (v == 10) + (v == 'str') + (-v);"],
    &["var tp = {}; tp[Symbol.toPrimitive] = function (h) { return h === 'number' ? 1 : h; }; var result = '' + (+tp) + (tp + '') + `${tp}` + (tp * 3) + (tp == 'default');"],
    &["var c = 0; var o = { valueOf: function () { c++; return c; } }; o++; var result = o + ',' + c;"],
    &["var k = { toString: function () { return 'k' + 1; } }; var obj = {}; obj[k] = 1; var result = obj.k1 + '' + (k in obj) + delete obj[k] + obj.k1;"],
    &["var result; try { ({ valueOf: function () { return {}; }, toString: function () { return {}; } }) + 1; } catch (e) { result = e.name; }"],
    &["var result; try { Symbol() * 1; } catch (e) { result = e.name; }"],
    &["var s = Symbol('q'); var w = Object(s); var result = typeof w + (w.valueOf() === s) + w.description + (w == s) + (Symbol() == 1);"],
    &["var parts = ''; var a = { valueOf: function () { parts += 'a'; return 1; } }; var b = { valueOf: function () { parts += 'b'; return 2; } }; var r = (a < b) + '' + (a > b) + (a + b); var result = r + parts;"],
    &["var big = ''; for (var i = 0; i < 50; i++) big += (i * 1.1).toFixed(3) + (i / 7).toPrecision(5) + (i * 13).toString(36); var result = big;"],
    &["var result = Object.prototype.toString.length + typeof Object(1) + Object(true).valueOf() + Object(5).toFixed(1) + Object.getOwnPropertyNames('hi').length;"],
    // Review round 1.
    &["Object.defineProperty(String.prototype, 'sx', { set: function (v) { String.prototype.got = typeof this + v; }, configurable: true }); 'a'.sx = 1; var result = String.prototype.got;"],
    &["'use strict'; Object.defineProperty(Number.prototype, 'nx', { set: function (v) { Number.prototype.got = typeof this + v; }, configurable: true }); (5).nx = 2; var result = Number.prototype.got;"],
    &["'use strict'; var result; try { 'abc'.length = 1; } catch (e) { result = e.name; }"],
    &["String.prototype[5] = 'z'; Object.prototype[7] = 'q'; var result = 'abc'[5] + 'abc'[7] + 'abc'[1];"],
    &["var s = ''; for (var i = 0; i < 2000; i++) s += 'x'; String.prototype.f = function () { return this.length + this[1999]; }; var r = 0; for (var j = 0; j < 50; j++) r = s.f(); var result = r;"],
    &["var w = new String('abc'); w[5] = 'q'; w[1] = 'no'; var result = w[1] + w[5] + Object.keys(w).length + delete w[0] + Object.isFrozen(w) + Object.getOwnPropertyDescriptor(w, 2).writable;"],
    &["var p = Object.create(new String('ab')); p[0] = 'x'; var result = p[0] + Object.hasOwn(p, 0);"],
    // Review round 2.
    &["var s = 'a'; for (var i = 0; i < 20; i++) s += s; s += 'b'; var w = new String(s); var result = w.length + w[1048576];"],
    &["var r = ''; for (var i = 0; i < 300; i++) r += (i * 1.1).toFixed(2) + (i / 3).toPrecision(4) + (i * 7.7).toExponential(3); var result = r;"],
];

#[test]
fn primitives_match_node() {
    match_node(PRIMITIVE_CASES);
}

#[test]
fn function_declarations_over_fixed_globals_throw() {
    let f = compile_script_source("function NaN() {}").unwrap();
    let mut vm = vm(false);
    let out = vm.run_script(&f).unwrap();
    let Outcome::Threw(v, None) = out else {
        panic!("{out:?}");
    };
    assert_eq!(
        vm.error_summary(v).map(|(n, _)| n).as_deref(),
        Some("TypeError")
    );
    let f = compile_script_source("var undefined = 1; var result = typeof undefined;").unwrap();
    assert!(matches!(vm.run_script(&f).unwrap(), Outcome::Returned(_)));
}

#[test]
fn function_declarations_bind_over_configurable_globals() {
    // CreateGlobalFunctionBinding (the Node harness can't run separate
    // global scripts, so the expected value is the spec's).
    let mut vm = vm(true);
    let got = run_scripts(
        &mut vm,
        &[
            "Object.defineProperty(globalThis, 'g', { value: 5, writable: false, enumerable: false, configurable: true });",
            "function g() {}",
            "var d = Object.getOwnPropertyDescriptor(globalThis, 'g'); var result = typeof g + d.writable + d.enumerable + d.configurable;",
        ],
    );
    let want: Vec<String> = "functiontruetruefalse"
        .encode_utf16()
        .map(|u| format!("{u:x}"))
        .collect();
    assert_eq!(got, format!("s:{}", want.join(",")));
    let got = run_scripts(
        &mut vm,
        &["function parseInt() { return 1; } var d = Object.getOwnPropertyDescriptor(globalThis, 'parseInt'); var result = parseInt() + '' + d.enumerable + d.configurable;"],
    );
    let want: Vec<String> = "1truefalse"
        .encode_utf16()
        .map(|u| format!("{u:x}"))
        .collect();
    assert_eq!(got, format!("s:{}", want.join(",")));
}
