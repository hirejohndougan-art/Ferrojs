//! Behaviour that only exists once the held Phase 1 lanes are combined:
//! places where one lane's code meets a feature another lane added
//! (D-129). Each script sets `log`; the expected strings come from
//! Node.js. Run with the heap verifier on, plain and under GC stress.

use ferrojs_compiler::compile_script_source;
use ferrojs_core::gc::CxOptions;
use ferrojs_core::heap::HeapOptions;
use ferrojs_vm::interp::Outcome;
use ferrojs_vm::{Vm, VmOptions};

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

/// Runs `src` and its jobs; global `log` afterwards.
fn run(src: &str, stress: bool) -> String {
    let mut vm = vm(stress);
    let f = compile_script_source(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    let out = vm.run_script(&f).expect("loads");
    assert!(matches!(out, Outcome::Returned(_)), "{src}: {out:?}");
    let out = vm.run_jobs();
    assert!(matches!(out, Outcome::Returned(_)), "{src}: jobs: {out:?}");
    let v = vm.global("log").expect("a log");
    String::from_utf16(&vm.string_units(v).expect("a string log")).unwrap()
}

const CASES: &[(&str, &str)] = &[
    // Array methods (1.13f, 1.13g) on primitives (wrappers, 1.13d): the
    // new wrapper object has to survive the method's allocations.
    (
        "var P = Array.prototype; var log = P.map.call('abc', function (c, i, o) { return c + i + typeof o; }).join() + '|' + P.concat.call('xy', 1, ['z']).length + '|' + P.slice.call('hello', 1, 4).join('') + '|' + P.filter.call('a1b2', function (c) { return c > '9'; }).join('') + '|' + P.reduce.call('abc', function (a, c) { return c + a; }) + '|' + P.join.call('abc', '-') + '|' + P.indexOf.call('abc', 'c') + '|' + P.reduceRight.call('abc', function (a, c) { return a + c; }) + '|' + P.concat.call(5)[0];",
        "a0object,b1object,c2object|3|ell|ab|cba|a-b-c|2|cba|5",
    ),
    (
        "var log = ''; ['x' + 'yz'].forEach(function (s) { log += Object.keys(s).join() + Object.values(s).join() + Object.entries(s).join(';') + Object.getOwnPropertyNames(s).join(); }); log += Object.assign({}, 'ab', null, 'cde').c + Object.keys(Object.assign({}, 'ab', 'cde')).join('');",
        "0,1,2x,y,z0,x;1,y;2,z0,1,2,lengthundefined012",
    ),
    // `@@species` (1.13c) in the array methods (1.13f) and Promise (1.14).
    (
        "var log = '' + (Array[Symbol.species] === Array) + (Promise[Symbol.species] === Promise); var d = Object.getOwnPropertyDescriptor(Array, Symbol.species); log += d.get.name + d.get.length + d.set + d.enumerable + d.configurable;",
        "truetrueget [Symbol.species]0undefinedfalsetrue",
    ),
    (
        "var log = ''; function C(n) { log += 'C' + n; this.length = 0; } var a = [1, 2, 3]; a.constructor = { get [Symbol.species]() { log += 's'; return C; } }; var m = a.map(function (x) { return x * 2; }); log += (m instanceof C) + '' + m[2] + Array.isArray(m); a.constructor = { [Symbol.species]: null }; log += Array.isArray(a.slice()); a.constructor = {}; log += Array.isArray(a.filter(function () { return true; })); a.constructor = { [Symbol.species]: 5 }; try { a.concat(); } catch (e) { log += e.name; }",
        "sC3true6falsetruetrueTypeError",
    ),
    (
        "var log = ''; Object.defineProperty(Array, Symbol.species, { value: undefined }); function A() {} A[Symbol.species] = function (n) { this.n = n; }; var a = [1, 2]; a.constructor = A; log += a.map(function (x) { return x; }).n; log += Array.isArray([3].map(function (x) { return x; }));",
        "2true",
    ),
    (
        "var log = ''; var p = Promise.resolve(1); function D(ex) { log += 'D'; ex(function (v) { log += 'r' + v; }, function () {}); } p.constructor = { [Symbol.species]: D }; log += (p.then(function (v) { return v + 1; }) instanceof D); var q = Promise.resolve(2); q.constructor = { [Symbol.species]: null }; log += (q.then() instanceof Promise); var r = Promise.resolve(3); r.constructor = { [Symbol.species]: 1 }; try { r.then(); } catch (e) { log += e.name; }",
        "truetrueTypeErrorr2",
    ),
    // `@@isConcatSpreadable`.
    (
        "var log = ''; var o = { length: 2, 0: 'a', 1: 'b' }; o[Symbol.isConcatSpreadable] = true; var n = [7, 8]; n[Symbol.isConcatSpreadable] = false; var g = { get [Symbol.isConcatSpreadable]() { log += 'g'; return undefined; } }; log += [0].concat(o, n, g).length + [].concat(o).join();",
        "5a,b",
    ),
    // Promise with symbols, wrappers and bound functions.
    (
        "var log = Object.prototype.toString.call(Promise.resolve()); Number.prototype.then = function (a, b) { 'use strict'; log += typeof this + typeof a + typeof b; }; Promise.prototype.catch.call(3, function () {}); delete Number.prototype.then; try { Promise.prototype.catch.call('s'); } catch (e) { log += e.name; } try { Promise.prototype.catch.call(null); } catch (e) { log += e.name; }",
        "[object Promise]numberundefinedfunctionTypeErrorTypeError",
    ),
    (
        "var log = ''; function f(a, b) { log += this.t + a + b; return a; } Promise.resolve(2).then(f.bind({ t: 'T' }, 1)).then(log.concat.bind('v')).then(function (v) { log += v; }); Promise.resolve([3, 4]).then(function (a) { return f.apply({ t: 'A' }, a); }); Promise.resolve(' x ').then(f.call.bind(String.prototype.trim)).then(function (s) { log += '<' + s + '>'; });",
        "T12A34<x>v1",
    ),
    (
        "var log = ''; [3, 1, 2].map(function (n) { return Promise.resolve(n); }).forEach(function (p) { p.then(function (v) { log += v; }); }); var P = new (Promise.bind(null, function (r) { r('b'); })); P.then(function (v) { log += v; }); log += JSON.stringify({ p: P, n: Math.max.apply(null, [1, 5, 2]), s: new String('q') });",
        "{\"p\":{},\"n\":5,\"s\":\"q\"}312b",
    ),
    (
        "var log = String(Math.max) + Promise.resolve + Promise.prototype.then + Promise + [].map + JSON.parse;",
        "function max() { [native code] }function resolve() { [native code] }function then() { [native code] }function Promise() { [native code] }function map() { [native code] }function parse() { [native code] }",
    ),
];

#[test]
fn lanes_combined_match_node() {
    for stress in [false, true] {
        for (src, want) in CASES {
            assert_eq!(&run(src, stress), want, "{src} (gc stress: {stress})");
        }
    }
}
