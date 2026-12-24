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
    // Classes (1.12e) constructed and called by built-ins (1.13f, 1.14).
    (
        "var log = ''; class A extends Array { sum() { return this.reduce(function (a, b) { return a + b; }, 0); } } var a = new A(1, 2, 3); log += a.length + '' + a.sum() + Array.isArray(a); var m = a.map(function (x) { return x * 2; }); log += (m instanceof A) + '' + m.sum() + m.constructor.name; class B extends Array { static get [Symbol.species]() { return Array; } } var b = new B(4, 5).filter(function () { return true; }); log += (b instanceof B) + b.join();",
        "36truetrue12Afalse4,5",
    ),
    (
        "var log = ''; class P extends Promise { constructor(f) { super(f); log += 'c'; } get tag() { return 't'; } } var p = new P(function (r) { r(1); }); var q = p.then(function (v) { log += 'v' + v; }); log += (q instanceof P) + q.tag; P.resolve(2).then(function (v) { log += 'w' + v; }).finally(function () { log += 'f'; });",
        "cctruetcccv1w2fccc",
    ),
    (
        "var log = ''; class C {} try { [1].map(C); } catch (e) { log += e.name; } try { C.call({}); } catch (e) { log += e.name; } try { C.bind({})(); } catch (e) { log += e.name; } Promise.resolve(1).then(C).catch(function (e) { log += 'r' + e.name; }); class D extends C { constructor() {} } function S() {} S.resolve = Promise.resolve; class E extends C { constructor() { super(); return 1; } } var a = [1]; a.constructor = { [Symbol.species]: D }; try { a.map(function () {}); } catch (e) { log += e.name; } a.constructor = { [Symbol.species]: E }; try { a.map(function () {}); } catch (e) { log += e.name; } var g = { valueOf: C }; try { +g; } catch (e) { log += e.name; }",
        "TypeErrorTypeErrorTypeErrorReferenceErrorTypeErrorTypeErrorrTypeError",
    ),
    // Bound functions as super constructors, and `new.target`.
    (
        "var log = ''; function F(a, b) { this.v = a + b; log += (new.target === G) + '|'; } F.prototype.m = function () { return 'm' + this.v; }; var BF = F.bind(null, 'x'); BF.prototype = F.prototype; class G extends BF { constructor(b) { super(b); } } var g = new G('y'); log += g.v + g.m() + (g instanceof G) + (g instanceof F); new (F.bind(null, 1))(2); class H {} var nt = null; class I { constructor() { nt = new.target; } } new (I.bind())(); log += nt === I; try { class Z extends F.bind() {} } catch (e) { log += e.name; }",
        "true|xymxytruetruefalse|trueTypeError",
    ),
    // Symbol, object and index keys in classes.
    (
        "var log = ''; var s = Symbol('d'); var n = 0; var k = { toString: function () { n++; return 'k' + n; } }; class C { [s]() { return 'sm'; } get [Symbol.toStringTag]() { return 'Tag'; } static [s] = 'st'; [k] = 1; static [k]() { return 'two'; } 7() { return 'seven'; } [Symbol.iterator] = function () {}; static ['1' + '0'] = 'ten'; } var c = new C(); var c2 = new C(); log += c[s]() + Object.prototype.toString.call(c) + C[s] + c.k1 + c2.k1 + C.k2() + n + c[7]() + C[10] + C.prototype[s].name + Object.getOwnPropertyDescriptor(C.prototype, Symbol.toStringTag).get.name + c[Symbol.iterator].name + Object.keys(C.prototype).length + Object.keys(c).join();",
        "sm[object Tag]st11two2seventen[d]get [Symbol.toStringTag][Symbol.iterator]0k1",
    ),
    (
        "var log = ''; class A { get [Symbol.for('q')]() { return 'g' + this.z; } set w(v) { this.ww = v; } m() { return 'Am'; } } A.prototype[3] = 'el'; class B extends A { constructor() { super(); this.z = 1; } t() { super.w = 5; super.u = 6; super[4] = 7; super[Symbol.for('n')] = 8; return super[Symbol.for('q')] + super.m() + super[3] + this.ww + this.u + this[4] + this[Symbol.for('n')] + super[{ toString: function () { return 'm'; } }](); } } log += new B().t(); Object.defineProperty(A.prototype, 'ro', { value: 1 }); class D extends A { t() { try { super.ro = 2; } catch (e) { return e.name; } } u() { Object.freeze(this); try { super.zz = 2; } catch (e) { return e.name; } } } log += new D().t() + new D().u(); class L extends Array { s() { super.length = 1; return this.length; } } log += new L(1, 2, 3).s();",
        "g1Amel5678AmTypeErrorTypeError1",
    ),
    // Classes with the Object built-ins, wrappers, JSON and rest arguments.
    (
        "var log = ''; class A { constructor(...r) { this.r = r; } toJSON() { return this.r; } } class B extends A {} log += JSON.stringify({ a: new B(1, ...[2, 3], 'x') }); class S extends String { up() { return this.toUpperCase(); } } var s = new S('abc'); log += s.up() + s.length + (s instanceof String); class N extends Number {} log += new N(4) + 1; class O extends Object { constructor() { super(1); } } log += (new O() instanceof O) + typeof new O(); log += Object.getOwnPropertyNames(class { static x = 1; }).join(); try { class X extends Symbol {} new X(); } catch (e) { log += e.name; } class Er extends Error { get name() { return 'Er'; } } log += new Er('msg') + (new Er() instanceof Er);",
        "{\"a\":[1,2,3,\"x\"]}ABC3true5trueobjectlength,name,prototype,xTypeErrorEr: msgtrue",
    ),
    (
        "var log = ''; class A { static make(...a) { return Reflect0(this, a); } } function Reflect0(c, a) { return new c(...a); } class B extends A { constructor(a, b) { super(); this.s = a + b; } } log += B.make('p', 'q').s; Object.setPrototypeOf(B, class { constructor() { this.other = 'o'; } }); log += new B(1, 2).other; Object.setPrototypeOf(B, Math.max); try { new B(1, 2); } catch (e) { log += e.name; }",
        "pqoTypeError",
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

/// Cases where V8 departs from the specification; the expected strings
/// follow ECMA-262 (review of the combined branch).
const SPEC_CASES: &[(&str, &str)] = &[
    // `super[key] op= v` converts the key once.
    (
        "var n = 0, k = { toString: function () { return 'p' + n++; } }; class A {} A.prototype.p0 = 1; class B extends A { t() { super[k] += 4; } u() { super[k] ||= 7; } } var b = new B(); b.t(); b.u(); var log = Object.keys(b).join() + ' ' + b.p0 + b.p1 + ' ' + n;",
        "p0,p1 57 2",
    ),
    // GetSuperBase runs before ToPropertyKey and before the right side.
    (
        "var log = ''; class A { m() {} set w(v) { log += 'A'; } } class B extends A { t() { return super[{ toString: function () { Object.setPrototypeOf(B.prototype, { m: 'X' }); return 'm'; } }]; } u() { super.w = (Object.setPrototypeOf(B.prototype, { set w(v) { log += 'X'; } }), 1); } } log += typeof new B().t(); Object.setPrototypeOf(B.prototype, A.prototype); new B().u();",
        "functionA",
    ),
];

#[test]
fn lanes_combined_follow_the_spec() {
    for stress in [false, true] {
        for (src, want) in SPEC_CASES {
            assert_eq!(&run(src, stress), want, "{src} (gc stress: {stress})");
        }
    }
}

/// Reading `super[k]` under many different keys keeps none of them (names
/// are interned for good, so this used to run out of memory).
#[test]
fn super_reads_do_not_intern_their_keys() {
    let mut vm = Vm::new(VmOptions {
        heap_size: 32 * ferrojs_core::cage::CHUNK_SIZE as u64,
        ..VmOptions::default()
    })
    .unwrap();
    let f = compile_script_source(
        "class A {} class B extends A { g(k) { return super[k]; } } var b = new B(), s = 0; \
         for (var i = 0; i < 300000; i++) if (b.g('k' + i) === undefined) s++;",
    )
    .unwrap();
    assert!(matches!(vm.run_script(&f).unwrap(), Outcome::Returned(_)));
    assert_eq!(vm.global("s").unwrap().as_number(), Some(300000.0));
}
