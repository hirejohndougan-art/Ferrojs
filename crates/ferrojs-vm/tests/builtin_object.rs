//! The Object built-ins (task 1.13a, D-070, D-071), checked against Node.js.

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
                        | ErrorKind::RestrictedProperty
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

/// Object built-ins (task 1.13a): each case leaves a string in `result`.
/// Run on Node and on FerroJS, with and without GC stress (every
/// allocation collects), so values built-ins hold across script calls
/// must be kept reachable.
const OBJECT_CASES: &[&[&str]] = &[
    &["var o = { b: 1, 2: 'x', a: 2, 0: 'y' }; o.c = 3; var k = Object.keys(o); var result = k.length + ':' + k[0] + k[1] + k[2] + k[3] + k[4];"],
    &["var o = { a: 1, b: 'two' }; var v = Object.values(o); var e = Object.entries(o); var result = v[0] + v[1] + e[1][0] + e[1][1] + e.length;"],
    &["var o = {}; Object.defineProperty(o, 'x', { value: 1 }); var d = Object.getOwnPropertyDescriptor(o, 'x'); var result = '' + d.value + d.writable + d.enumerable + d.configurable + Object.keys(o).length;"],
    &["var o = { base: 2 }; Object.defineProperty(o, 'g', { get: function () { return this.base * 21; }, set: function (v) { this.base = v; }, enumerable: true }); o.g = 3; var result = o.g + ',' + Object.values(o)[1];"],
    &["var o = {}; Object.defineProperty(o, 'x', { value: 1 }); var result; try { Object.defineProperty(o, 'x', { value: 2 }); } catch (e) { result = e.name; }"],
    &["var result; try { Object.defineProperty({}, 'x', { get: 5 }); } catch (e) { result = e.name; }"],
    &["var result; try { Object.defineProperty({}, 'x', { value: 1, set: function () {} }); } catch (e) { result = e.name; }"],
    &["var o = {}; Object.defineProperty(o, 5, { value: 'v', enumerable: true }); o[5] = 'w'; o[2] = 'z'; var result = Object.keys(o)[0] + Object.keys(o)[1] + o[5] + delete o[5] + delete o[2];"],
    &["var f = Object.freeze({ a: 1, 0: 2 }); f.a = 3; f[0] = 4; f.n = 1; var result = '' + f.a + f[0] + f.n + Object.isFrozen(f) + Object.isSealed(f) + Object.isExtensible(f);"],
    &["'use strict'; var f = Object.freeze({ a: 1 }); var result; try { f.a = 2; } catch (e) { result = e.name; }"],
    &["'use strict'; var f = Object.freeze({ 0: 1 }); var result; try { f[0] = 2; } catch (e) { result = e.name; }"],
    &["var s = Object.seal({ a: 1 }); s.a = 5; var result = '' + s.a + delete s.a + Object.isSealed(s) + Object.isFrozen(s);"],
    &["var p = Object.preventExtensions({ a: 1 }); p.b = 2; p[0] = 1; var result = '' + p.b + p[0] + Object.isExtensible(p) + Object.isFrozen(Object.preventExtensions({}));"],
    &["var c = Object.create({ z: 1 }, { p: { value: 2, enumerable: true }, q: { value: 3 } }); var result = '' + c.z + c.p + c.q + Object.keys(c).length;"],
    &["var n = Object.create(null); var result = Object.getPrototypeOf(n) + typeof n.toString;"],
    &["var result; try { Object.create(5); } catch (e) { result = e.name; }"],
    &["var proto = { hi: function () { return 'hi' + this.n; } }; var o = { n: 1 }; Object.setPrototypeOf(o, proto); var result = o.hi() + proto.isPrototypeOf(o) + Object.prototype.isPrototypeOf(o);"],
    &["var a = {}; var b = Object.create(a); var result; try { Object.setPrototypeOf(a, b); } catch (e) { result = e.name; }"],
    &["var log = ''; var src = {}; Object.defineProperty(src, 'a', { get: function () { log += 'g'; return 1; }, enumerable: true }); src.b = 2; var t = Object.assign({}, src, null, 'xy', 3); var result = log + t.a + t.b + t[0] + t[1];"],
    &["var result; try { Object.assign(Object.freeze({ a: 1 }), { a: 2 }); } catch (e) { result = e.name; }"],
    &["var result = '' + Object.is(NaN, NaN) + Object.is(0, -0) + Object.is('ab', 'a' + 'b');"],
    &["var o = { a: 1 }; Object.defineProperty(o, 'h', { value: 1 }); var result = '' + o.hasOwnProperty('a') + o.hasOwnProperty('h') + o.hasOwnProperty('toString') + o.propertyIsEnumerable('a') + o.propertyIsEnumerable('h') + Object.hasOwn(o, 'h');"],
    &["var result = String({}) + Object.prototype.toString() + ({}).toLocaleString();"],
    &["var result = String({ toString: function () { return 'T' + this.k; }, k: 1 });"],
    &["var result = String({ toString: undefined, valueOf: function () { return 'V'; } });"],
    &["var result; try { String({ toString: function () { return {}; }, valueOf: function () { return {}; } }); } catch (e) { result = e.name; }"],
    &["var result = new Error({ toString: function () { return 'm' + 1; } }).message;"],
    &["var e = new Error('m'); var o = { get name() { return 'g'; }, message: 'x' }; o.toString = e.toString; var result = o.toString();"],
    &["var result = new Error('m', { get cause() { return 'c' + 1; } }).cause;"],
    &["var o = {}; var result = (o.valueOf() === o) + ',' + (Object(o) === o) + typeof Object() + typeof new Object(null);"],
    &["var k = { toString: function () { return 'key'; } }; var o = {}; Object.defineProperty(o, k, { value: 7, enumerable: true }); var result = Object.keys(o)[0] + o.key + o.hasOwnProperty(k);"],
    &["var result = Object.length + Object.name + Object.keys.length + Object.defineProperty.length + (Object.prototype.constructor === Object) + Object.keys(Object).length + Object.keys(Object.prototype).length;"],
    &["var result; try { new Object.keys({}); } catch (e) { result = e.name; }"],
    &["var o = { a: 1 }; Object.defineProperty(o, 'g', { get: function () { return 2; } }); var d = Object.getOwnPropertyDescriptors(o); var result = Object.keys(d).length + typeof d.g.get + d.a.value + d.g.set;"],
    &["var a = Object.freeze(Object.keys({ x: 1 })); var d = Object.getOwnPropertyDescriptor(a, 'length'); var result = '' + d.value + d.writable + d.enumerable + d.configurable + Object.isFrozen(a);"],
    &["var a = Object.keys({ x: 1, y: 2, z: 3 }); Object.defineProperty(a, 'length', { value: 1 }); var result = a.length + a[0] + a[1];"],
    &["var a = Object.keys({ x: 1, y: 2 }); Object.defineProperty(a, 1, { value: 'k', configurable: false }); Object.defineProperty(a, 'length', { value: 0 }); var result = a.length;", "Object.defineProperty(a, 'length', { value: 2, writable: false }); var result = a.length + ',' + Object.getOwnPropertyDescriptor(a, 'length').writable;"],
    &["var result; try { Object.defineProperty(Object.keys({}), 'length', { value: -1 }); } catch (e) { result = e.name; }"],
    // ArraySetLength converts a non-number length with ToUint32 and then
    // ToNumber (two conversions), before reading the old length.
    &["var a = [1, 2]; a.length = '3'; var result = a.length + ',' + (2 in a);"],
    &["var a = [1, 2, 3]; var n = 0; a.length = { valueOf: function () { n++; return 1; } }; var result = a.length + ',' + n + ',' + a[0];"],
    &["var a = [1, 2]; var result; try { a.length = 'x'; } catch (e) { result = e.name + a.length; }"],
    &["var a = [1, 2]; var result; try { Object.defineProperty(a, 'length', { value: { valueOf: function () { return 1.5; } } }); } catch (e) { result = e.name + a.length; }"],
    &["var a = [1, 2]; a.length = true; var result = a.length; a.length = null; result += ',' + a.length;"],
    &["var a = [1, 2, 3]; a.length = { valueOf: function () { Object.defineProperty(a, 'length', { value: 0, writable: false }); return 2; } }; var result = a.length + ',' + Object.getOwnPropertyDescriptor(a, 'length').writable;"],
    &["'use strict'; var a = [1, 2, 3]; var result; try { a.length = { valueOf: function () { Object.defineProperty(a, 'length', { writable: false }); return 1; } }; } catch (e) { result = e.name + a.length; }"],
    &["var a = [1, 2, 3]; var s = ''; a.length = { valueOf: function () { s += 'v'; var b = []; for (var i = 0; i < 200; i++) b.push({ i: i }); return 1; }, toString: function () { s += 't'; return '9'; } }; var result = a.length + s;"],
    &["var o = {}; o.toString = Object.prototype.toLocaleString; var result; try { String(o); } catch (e) { result = e.name; }"],
    &["var get = 0; var o = { get toString() { get++; return function () { return 'via getter'; }; } }; var result = String(o) + get;"],
    &["var big = {}; for (var i = 0; i < 300; i++) big['k' + i] = i; var k = Object.keys(big); var v = Object.values(big); var result = k.length + k[299] + v[150];"],
    &["var ks = ''; var o = {}; for (var i = 0; i < 40; i++) { Object.defineProperty(o, i * 3, { value: i, enumerable: i % 2 === 0, writable: true, configurable: true }); } var k = Object.keys(o); var result = k.length + ',' + k[19] + ',' + o[117];"],
    // Review findings (round 1).
    &["Object.defineProperty(Object.prototype, 0, { value: 'P', configurable: true }); var k = Object.keys({ a: 1, b: 2 }); var o = { 0: 5 }; var result = k[0] + Object.hasOwn(k, 0) + Object.entries({ x: 1 }).length + o[0];"],
    &["Object.defineProperty(Object.prototype, 1, { value: 'P', configurable: true }); var o = {}; o[1] = 2; var result = o[1] + Object.hasOwn(o, 1);"],
    &["var result; try { Object.setPrototypeOf(Object.prototype, Object.create(null)); } catch (e) { result = e.name; } result += Object.setPrototypeOf(Object.prototype, null) === Object.prototype;"],
    &["var a = Object.keys({ x: 1 }); var result; try { Object.defineProperty(a, 'length', { value: -1, configurable: true }); } catch (e) { result = e.name; }"],
    &["var a = Object.keys({ a: 1, b: 2, c: 3, d: 4, e: 5 }); Object.defineProperty(a, 2, { value: 'nc', configurable: false }); Object.defineProperty(a, 'length', { value: 1 }); var result = a.length + a[0] + a[1] + a[2] + a[3];"],
    &["var a = Object.keys({ a: 1, b: 2, c: 3 }); Object.freeze(a); var o = {}; for (var i = 0; i < 50; i++) o[i * 7] = i; Object.defineProperty(o, 3, { value: 'x', enumerable: false }); var result = Object.keys(o).length + ',' + Object.values(o)[49] + ',' + Object.isFrozen(a) + Object.isSealed(Object.seal(o)) + Object.isFrozen(o);"],
    &["var n = 0; for (var i = 0; i < 2000; i++) { if (Object.hasOwn({ k1: 1 }, 'unseen-key-' + i)) n++; } var result = n + ({ k5: 1 }).hasOwnProperty('k' + 5) + ({}).propertyIsEnumerable('zz' + 1);"],
    // Review findings (round 2).
    &["var keepit; var o = { 0: { v: 'zero' }, get a() { delete o[0]; keepit = { v: 'IMPOSTOR' }; return 'A'; } }; var vs = Object.values(o); var result = vs[0].v + vs[1] + vs.length;"],
    &["var o = {}; for (var i = 0; i < 3000; i++) o['p' + i] = i; var result = Object.keys(o).length + Object.values(o)[2999] + Object.entries(o)[5][0] + Object.getOwnPropertyNames(o).length;"],
];

#[test]
fn object_builtins_match_node() {
    match_node(OBJECT_CASES);
}

#[test]
fn unfinished_builtins_fail_cleanly() {
    // Function.prototype's `arguments` and `caller` and Array.prototype's
    // other methods come later: reaching for one fails cleanly instead of
    // finding Object.prototype's or `undefined`.
    for src in [
        "var a = Object.keys({ x: 1 }); var result = a.toLocaleString();",
        "var result = (function () {}).constructor;",
        "var o = {}; var result = o.__proto__;",
        "var result = Object.hasOwn(String, 'raw');",
        "var result = Object.prototype.hasOwnProperty('__proto__');",
        "var result = Object.getOwnPropertyNames(Object.getPrototypeOf(Object.keys({})));",
        "var result = Object.getOwnPropertyNames(Object.prototype);",
        "var result = typeof Object.fromEntries;",
        "var result = 'groupBy' in Object;",
        "var result = typeof Object.create(Object).fromEntries;",
        "var result = 'raw' in Object.create(String);",
        "var src = {}; Object.defineProperty(src, '__proto__', { value: {}, enumerable: true }); var result = Object.assign({}, src);",
        "var g = (function () { return this; })(); var result = Object.getOwnPropertyNames(g);",
    ] {
        let f = compile_script_source(src).unwrap();
        assert_eq!(
            vm(false).run_script(&f).unwrap(),
            Outcome::Threw(Value::UNDEFINED, None),
            "{src}"
        );
    }
    // 1.13f's members exist now.
    for src in done_cases() {
        let f = compile_script_source(src).unwrap();
        assert!(
            matches!(vm(false).run_script(&f).unwrap(), Outcome::Returned(_)),
            "{src}"
        );
    }
    // Own properties still win.
    let f = compile_script_source(
        "var a = Object.keys({ x: 1 }); a.toString = function () { return 'own'; }; var result = String(a);",
    )
    .unwrap();
    let mut vm = vm(false);
    assert!(matches!(vm.run_script(&f).unwrap(), Outcome::Returned(_)));
    let v = vm.global("result").unwrap();
    assert_eq!(show(&vm, v), "s:6f,77,6e");
    // Global names on the global object's prototype chain resolve (side
    // task global-corpus): `toString` is Object.prototype's, called with
    // `this` undefined, run in the same realm (Node.js: "function", "[object Undefined]").
    let f = compile_script_source(
        "var result = typeof toString + (toString() === '[object Undefined]');",
    )
    .unwrap();
    assert!(matches!(vm.run_script(&f).unwrap(), Outcome::Returned(_)));
    let v = vm.global("result").unwrap();
    assert_eq!(show(&vm, v), "s:66,75,6e,63,74,69,6f,6e,74,72,75,65");
}

/// Lookups that failed cleanly until task 1.13f added the members.
fn done_cases() -> [&'static str; 10] {
    [
        // 1.13b's.
        "var result = (function () {}).toLocaleString();",
        "var result = String(function () {});",
        "var result = Object.hasOwn(Object.getPrototypeOf(function () {}), 'call');",
        "var o = Object.create(function () {}); var result = typeof o.call;",
        "var o = Object.create(function () {}); try { String(o); } catch (e) { var result = e.name; }",
        "var a = Object.keys({ x: 1 }); var result = a.toString();",
        "var a = Object.keys({ x: 1 }); var result = typeof a.push;",
        "var a = Object.keys({ x: 1 }); var result = 'push' in a;",
        "var a = Object.keys({ x: 1 }); var result = a.constructor;",
        "var result = String(Object.keys({ x: 1 }));",
    ]
}
