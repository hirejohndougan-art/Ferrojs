//! Global identifier references that resolve to something other than an
//! own data property of the global object (side task global-corpus):
//! accessors on the global object and properties on its prototype chain.
//! GetBindingValue and SetMutableBinding of the global object record
//! (ECMA-262 §9.1.1.2.5-6) go through HasProperty, Get and Set, so a
//! getter or setter runs with the global object as `this` and inherited
//! properties resolve. Each script sets `log`. The expected strings follow
//! the spec; the cases Node.js agrees on are also in
//! `tests/diff/globals/global-object.js`, and the ones where its `vm`
//! global object or V8 itself differs from the spec (marked below) are
//! only here. Run with the heap
//! verifier on, plain and under GC stress.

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

/// Runs `src`; global `log` afterwards.
fn run(src: &str, stress: bool) -> String {
    let mut vm = vm(stress);
    let f = compile_script_source(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    let out = vm.run_script(&f).expect("loads");
    assert!(matches!(out, Outcome::Returned(_)), "{src}: {out:?}");
    let v = vm.global("log").expect("a log");
    String::from_utf16(&vm.string_units(v).expect("a string log")).unwrap()
}

const CASES: &[(&str, &str)] = &[
    // A getter on the global object, read as a binding, by typeof and
    // from a nested function.
    (
        "var n = 0; Object.defineProperty(globalThis, 'c', { get: function () { return ++n; }, configurable: true }); var log = '' + c + c + typeof c + (function () { return (function () { return c; })(); })() + n;",
        "12number44",
    ),
    // The getter's `this` is the global object (Node's vm: not).
    (
        "Object.defineProperty(globalThis, 'me', { get: function () { return this === globalThis; }, configurable: true }); var log = '' + me + (function () { 'use strict'; return me; })();",
        "truetrue",
    ),
    // A getter that throws: catchable, nothing left behind.
    (
        "Object.defineProperty(globalThis, 'boom', { get: function () { throw new RangeError('x'); }, configurable: true }); var log = ''; try { boom; } catch (e) { log += e.name; } try { typeof boom; } catch (e) { log += e.name; }",
        "RangeErrorRangeError",
    ),
    // A setter, sloppy and strict, with the global object as `this`
    // (Node's vm: not), and compound assignment through both halves.
    (
        "var seen = []; Object.defineProperty(globalThis, 's', { set: function (v) { seen.push(v + ':' + (this === globalThis)); }, configurable: true }); s = 1; (function () { 'use strict'; s = 2; })(); var store = 10; Object.defineProperty(globalThis, 'acc', { get: function () { return store; }, set: function (v) { store = v; }, configurable: true }); acc += 5; acc++; var log = seen.join() + '|' + store + typeof s;",
        "1:true,2:true|16undefined",
    ),
    // A getter without a setter: sloppy assignment is ignored, strict
    // assignment is a TypeError (Node's vm: ignored).
    (
        "Object.defineProperty(globalThis, 'g', { get: function () { return 1; }, configurable: true }); g = 2; var log = '' + g; try { (function () { 'use strict'; g = 3; })(); log += 'no throw'; } catch (e) { log += e.name; }",
        "1TypeError",
    ),
    // Inherited properties resolve; an inherited setter runs and creates
    // no own property (Node's vm: creates one).
    (
        "Object.prototype.p = 'proto'; var log = p + typeof p + typeof hasOwnProperty; delete Object.prototype.p; log += typeof p; var got; Object.defineProperty(Object.prototype, 'ps', { set: function (v) { got = v + ':' + (this === globalThis); }, configurable: true }); ps = 'x'; log += got + globalThis.hasOwnProperty('ps'); delete Object.prototype.ps;",
        "protostringfunctionundefinedx:truefalse",
    ),
    // Assigning an inherited writable data property creates an own one,
    // strict or not: the name resolves (HasBinding is HasProperty,
    // §9.1.1.2.1), so strict code reaches Set rather than a
    // ReferenceError (V8 throws one here). An inherited read-only one
    // refuses (a TypeError in strict code) and leaves no own property.
    (
        "Object.prototype.w = 1; (function () { 'use strict'; w = 2; })(); var log = '' + Object.prototype.w + globalThis.hasOwnProperty('w') + w; Object.defineProperty(Object.prototype, 'ro', { value: 1, writable: false, configurable: true }); ro = 2; log += ro + ':' + globalThis.hasOwnProperty('ro'); try { (function () { 'use strict'; ro = 3; })(); } catch (e) { log += e.name; }",
        "1true21:falseTypeError",
    ),
    // Calling an inherited method by name passes `this` undefined.
    (
        "var log = ''; try { hasOwnProperty('x'); } catch (e) { log += e.name; }",
        "TypeError",
    ),
    // Unresolvable names: a ReferenceError for reads and strict writes,
    // `undefined` for typeof, an implicit global for sloppy writes.
    (
        "var log = typeof nope; try { nope; } catch (e) { log += e.name; } try { (function () { 'use strict'; nope2 = 1; })(); } catch (e) { log += e.name; } log += typeof nope2; nope3 = 4; var d = Object.getOwnPropertyDescriptor(globalThis, 'nope3'); log += nope3 + ':' + d.writable + d.enumerable + d.configurable;",
        "undefinedReferenceErrorReferenceErrorundefined4:truetruetrue",
    ),
    // A getter that deletes itself: the next read is unresolvable.
    (
        "Object.defineProperty(globalThis, 'once', { get: function () { delete globalThis.once; return 'first'; }, configurable: true }); var log = once + typeof once; try { once; } catch (e) { log += e.name; }",
        "firstundefinedReferenceError",
    ),
    // A getter or setter that reads or assigns its own name recurses as
    // calls from the instruction (D-059), so deep recursion is a
    // RangeError well past the native-call limit; through `typeof` the
    // getter is called from the runtime function, bounded by the
    // native-call limit.
    (
        "var n = 0; Object.defineProperty(globalThis, 'r', { get: function () { n++; return r; }, configurable: true }); var log = ''; try { r; } catch (e) { log += e.name + (n > 1000); } var m = 0; Object.defineProperty(globalThis, 'w', { set: function (v) { m++; w = v; }, configurable: true }); try { w = 1; } catch (e) { log += e.name + (m > 1000); } var k = 0; Object.defineProperty(globalThis, 't', { get: function () { k++; return typeof t; }, configurable: true }); try { typeof t; } catch (e) { log += e.name + (k > 10); }",
        "RangeErrortrueRangeErrortrueRangeErrortrue",
    ),
    // `var` makes a non-configurable property (Node's vm: configurable).
    (
        "var v = 1; var d = Object.getOwnPropertyDescriptor(globalThis, 'v'); var log = '' + d.writable + d.enumerable + d.configurable + delete globalThis.v;",
        "truetruefalsefalse",
    ),
];

#[test]
fn global_bindings_follow_the_spec() {
    for stress in [false, true] {
        for (src, want) in CASES {
            assert_eq!(run(src, stress), *want, "{src} (gc stress {stress})");
        }
    }
}
