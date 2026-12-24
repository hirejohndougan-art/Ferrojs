//! Symbols (task 1.13c, D-073), checked against Node.js.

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

/// Symbols: each case leaves a string in `result`; run with and without
/// GC stress.
const SYMBOL_CASES: &[&[&str]] = &[
    &["var s = Symbol('d'); var result = typeof s + s.toString() + s.description + String(Symbol());"],
    &["var a = Symbol('x'), b = Symbol('x'); var result = '' + (a === b) + (a === a) + Object.is(a, a);"],
    &["var result = '' + (Symbol.for('k') === Symbol.for('k')) + Symbol.keyFor(Symbol.for('k')) + Symbol.keyFor(Symbol('k'));"],
    &["var s = Symbol('p'); var o = {}; o[s] = 1; o.a = 2; var result = o[s] + ',' + Object.keys(o).length + Object.getOwnPropertySymbols(o).length + (Object.getOwnPropertySymbols(o)[0] === s) + (s in o);"],
    &["var s = Symbol(); var o = { [s]: 'lit', get [Symbol.for('g')]() { return 'got'; } }; var result = o[s] + o[Symbol.for('g')];"],
    &["var s = Symbol(); var o = {}; o[s] = 1; var result = '' + delete o[s] + (s in o) + o[s];"],
    &["var result; try { new Symbol(); } catch (e) { result = e.name; }"],
    &["var result; try { Symbol() + ''; } catch (e) { result = e.name; }"],
    &["var result; try { String({ toString: function () { return Symbol(); } }); } catch (e) { result = e.name; }"],
    &["var result = Symbol.iterator.toString() + Symbol.asyncIterator.description + (typeof Symbol.toPrimitive);"],
    &["var t = {}; t[Symbol.toStringTag] = 'T'; var result = String(t) + Object.prototype.toString.length;"],
    &["var o = {}; Object.defineProperty(o, Symbol.toStringTag, { get: function () { return 'G' + 1; } }); var result = String(o);"],
    &["var s = Symbol('q'); var src = {}; src[s] = 'v'; var c = Object.assign({}, src); var result = c[s] + Object.getOwnPropertyDescriptors(src)[s].value;"],
    &["var s = Symbol(); var f = Object.freeze({ [s]: 1 }); f[s] = 2; var result = f[s] + '' + Object.isFrozen(f);"],
    &["var syms = {}; for (var i = 0; i < 200; i++) syms[Symbol('n' + i)] = i; var l = Object.getOwnPropertySymbols(syms); var result = l.length + l[199].description + syms[l[100]];"],
    &["var s = Symbol('z'); var result = s.valueOf() === s ? Symbol.prototype[Symbol.toPrimitive].name : 'no';"],
    &["var d = Object.getOwnPropertyDescriptor(Symbol.prototype, 'description'); var result = typeof d.get + d.set + d.configurable + d.get.name;"],
    &["var d = Object.getOwnPropertyDescriptor(Symbol, 'iterator'); var result = '' + d.writable + d.enumerable + d.configurable + Symbol.length + Symbol.for.length;"],
    &["var o = { a: 1 }; o[Symbol('k')] = 2; var result = Object.keys(o).length + ',' + Object.values(o).length + ',' + Object.getOwnPropertyNames(o).length;"],
    &["var result = '' + Symbol(undefined).description + Symbol(null).description + Symbol(1.5).description;"],
    // Review round 1.
    &["var k = { toString: function () { return Symbol('fresh' + 1); } }; var o = {}; var imp = {}; function churn() { for (var i = 0; i < 30; i++) imp['p' + i] = Symbol('impostor' + i); return 7; } Object.defineProperty(o, k, { get value() { return churn(); }, enumerable: true }); var s = Object.getOwnPropertySymbols(o); var result = s.length + ',' + s[0].description + ',' + o[s[0]];"],
    &["var src = {}; for (var i = 0; i < 64; i++) src['x' + i] = i; for (var i = 0; i < 64; i++) delete src['x' + i]; var victim = Symbol('victim'); var imp = {}; Object.defineProperty(src, 'a', { enumerable: true, get: function () { delete src[victim]; for (var i = 0; i < 30; i++) imp[i] = Symbol('impostor' + i); return 1; } }); src[victim] = 1; var t = Object.assign({}, src); var syms = Object.getOwnPropertySymbols(t); var result = syms.length + ',' + (syms[0] ? syms[0].description : '') + ',' + t.a;"],
    &["var result; try { `${Symbol()}`; } catch (e) { result = e.name; }"],
    &["var d = Object.getOwnPropertyDescriptor(Symbol.prototype, 'description'); var o = { g: d.get }; var result; try { o.g(); } catch (e) { result = e.name; }"],
    // Review round 2.
    &["var o = {}; o[Symbol.toPrimitive] = function (h) { return 'k' + h; }; var q = {}; Object.defineProperty(q, o, { value: 1, enumerable: true }); var result = String(o) + Symbol(o).description + Object.keys(q)[0] + ({ kstring: 1 }).hasOwnProperty(o);"],
    &["var o = {}; o[Symbol.toPrimitive] = function () { return {}; }; var result; try { String(o); } catch (e) { result = e.name; }"],
    &["var o = {}; o[Symbol.toPrimitive] = 5; var result; try { String(o); } catch (e) { result = e.name; }"],
    &["var o = { toString: function () { return 'ts'; } }; o[Symbol.toPrimitive] = undefined; var result = String(o);"],
    &["Symbol.prototype.ots = Object.prototype.toString; delete Symbol.prototype[Symbol.toStringTag]; Object.prototype[Symbol.toStringTag] = 'Q'; var result = Symbol().ots();"],
];

#[test]
fn symbols_match_node() {
    match_node(SYMBOL_CASES);
}

#[test]
fn unfinished_symbol_members_fail_cleanly() {
    // Function.prototype[@@hasInstance] (1.13b) and
    // Array.prototype[@@iterator] (1.13f) don't exist yet.
    for src in [
        "var result = typeof (function () {})[Symbol.hasInstance];",
        "var result = Symbol.hasInstance in Object.getPrototypeOf(function () {});",
        "var result = Object.getPrototypeOf(function () {}).hasOwnProperty(Symbol.hasInstance);",
        "var result = Object.getOwnPropertySymbols(Object.getPrototypeOf(function () {}));",
        "var result = typeof Object.keys({})[Symbol.iterator];",
        "var result = Symbol.iterator in Object.keys({});",
        "var result = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(Object.keys({})), Symbol.unscopables);",
        "var F = function () {}; Object.defineProperty(F, Symbol.hasInstance, { value: function () { return true; } }); var result = 1 instanceof F;",
        "var F = {}; F[Symbol.hasInstance] = function () { return true; }; var result = 1 instanceof F;",
        "var f = function () {}; f[Symbol.hasInstance] = 1;",
        "var a = Object.keys({}); a[Symbol.unscopables] = 1;",
        "var FP = Object.getPrototypeOf(function () {}); var result = delete FP[Symbol.hasInstance];",
        "var FP = Object.getPrototypeOf(function () {}); Object.defineProperty(FP, Symbol.hasInstance, { value: 1 });",
        "var G = Object.create(function () {}); var result = 1 instanceof G;",
    ] {
        let f = compile_script_source(src).unwrap();
        assert_eq!(
            vm(false).run_script(&f).unwrap(),
            Outcome::Threw(Value::UNDEFINED, None),
            "{src}"
        );
    }
}
