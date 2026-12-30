//! `Array`, `Array.isArray`, `Array.of` and `Array.prototype`'s
//! non-callback methods (task 1.13f, D-125): every case gives Node's
//! result, with the heap verifier on and again under GC stress.

use ferrojs_compiler::compile_script_source;
use ferrojs_core::gc::CxOptions;
use ferrojs_core::heap::HeapOptions;
use ferrojs_value::{Kind, Value};
use ferrojs_vm::interp::Outcome;
use ferrojs_vm::{Vm, VmOptions};

// `node_results`; its case lists are run by `scripts.rs`.
#[allow(dead_code)]
mod node {
    include!("../../ferrojs-compiler/tests/common/script_cases.rs");
    pub fn results(cases: &[&[&str]]) -> Option<Vec<String>> {
        node_results(cases)
    }
}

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

fn run(vm: &mut Vm, sources: &[&str]) -> String {
    for src in sources {
        let f = compile_script_source(src).unwrap_or_else(|e| panic!("{src}: {e}"));
        let base = vm.stack_top();
        let out = vm.run_script(&f).expect("loads");
        assert_eq!(vm.stack_top(), base, "the stack unwinds after a run");
        match out {
            Outcome::Returned(_) => {}
            Outcome::Threw(v, _) => {
                return match vm.error_summary(v) {
                    Some((name, _)) => format!("throw:{name}"),
                    None => format!("throw:{}", show(vm, v)),
                }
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
    let Some(expected) = node::results(cases) else {
        eprintln!("node is not on the PATH; skipping the Node comparison");
        return;
    };
    assert_eq!(expected.len(), cases.len());
    for stress in [false, true] {
        for (case, want) in cases.iter().zip(&expected) {
            let got = run(&mut vm(stress), case);
            assert_eq!(&got, want, "{case:?} (gc stress: {stress})");
        }
    }
}

#[test]
fn constructor_and_statics_match_node() {
    match_node(&[
        &["var result = Array(3).length + ',' + Array('x')[0] + ',' + new Array(1, 2).join('');"],
        &["var result; try { Array(-1); } catch (e) { result = e.name; }"],
        &["var result; try { new Array(2.5); } catch (e) { result = e.name; }"],
        &["var result = Array.isArray([]) + ',' + Array.isArray({}) + ',' + Array.isArray(Array.prototype);"],
        &["var result = Array.of(1, 'b', null).join('|') + Array.of().length;"],
        &["var result = [].constructor === Array && Array.prototype.constructor === Array;"],
    ]);
}

#[test]
fn moving_methods_match_node() {
    match_node(&[
        // Dense moves inside the store, with holes moved as holes.
        &["var a = []; for (var i = 0; i < 40; i++) a[i] = i; delete a[7]; a.shift(); \
           var result = a.join() + ':' + (6 in a) + (5 in a) + a.length;"],
        &["var a = []; for (var i = 0; i < 40; i++) a[i] = i; delete a[3]; a.unshift('x', 'y'); \
           var result = a.join() + ':' + (5 in a) + a.length;"],
        // A length past the store's capacity.
        &["var a = Array(100); a[0] = 'z'; a.unshift(1, 2, 3); var result = a.length + a[3] + (50 in a);"],
        &["var a = []; for (var i = 0; i < 40; i++) a[i] = i; \
           var d = a.splice(3, 20, 'p'); var result = d.join() + '/' + a.join() + a.length;"],
        &["var a = []; for (var i = 0; i < 40; i++) a[i] = i; \
           a.splice(30, 0, 'p', 'q', 'r'); var result = a.join() + a.length;"],
        &["var a = [1, , 3, , 5]; a.reverse(); var result = a.join() + (1 in a) + (3 in a);"],
        // Once a non-writable element exists anywhere, the general path.
        &["Object.freeze([1]); var a = []; for (var i = 0; i < 40; i++) a[i] = i; delete a[7]; a.shift(); \
           a.unshift('u'); a.splice(2, 5); a.splice(1, 0, 'v', 'w'); var result = a.join() + (7 in a) + a.length;"],
        // Objects and strings moved by one memmove (side task side-shift-speed): each
        // still reads back after the moves and the garbage that follows
        // (collections under GC stress, the heap verifier on).
        &["var a = []; for (var i = 0; i < 40; i++) a[i] = i % 2 ? { v: i } : 's' + i; \
           a.shift(); a.unshift({ v: 'u' }, 'w'); a.splice(5, 3, 'x'); a.splice(9, 1, { v: 'y' }, 'z', 7); \
           var g = []; for (var i = 0; i < 300; i++) g.push({ i: i }); \
           var result = a.map(function (e) { return typeof e === 'object' ? e.v : e; }).join() + a.length;"],
        &["var q = []; for (var i = 0; i < 30; i++) q.push({ v: i }); var s = 0; \
           for (var i = 0; i < 60; i++) { q.push({ v: i }); var e = q.shift(); s += e.v; 'k' + i; } \
           var result = s + ':' + q.map(function (e) { return e.v; }).join();"],
        // An element on the prototype takes part in the moves.
        &["var a = []; for (var i = 0; i < 30; i++) a[i] = i; delete a[10]; Array.prototype[10] = 'P'; \
           a.shift(); var result = a[9] + ',' + a.hasOwnProperty(9) + ',' + a[10]; delete Array.prototype[10];"],
    ]);
}

#[test]
fn frozen_and_sealed_arrays_refuse_match_node() {
    match_node(&[
        &["var a = Object.freeze([1, 2]); var result; try { a.push(); } catch (e) { result = e.name; }"],
        &["var a = Object.freeze([1, 2]); var result; try { a.shift(); } catch (e) { result = e.name + a.join(); }"],
        &["var a = Object.seal([1, 2, 3]); var result; try { a.pop(); } catch (e) { result = e.name + a.length; }"],
        &["var a = Object.preventExtensions([1, , 3]); var result; try { a.reverse(); } catch (e) { result = e.name + a.join(); }"],
    ]);
}

#[test]
fn searching_and_joining_match_node() {
    match_node(&[
        &["var a = [1, 2, NaN, 2, undefined, -0]; var result = [a.indexOf(2), a.lastIndexOf(2), \
           a.indexOf(NaN), a.includes(NaN), a.indexOf(0), a.includes(undefined), a.at(-1)].join();"],
        &["var a = [1, , 3]; var result = a.includes(undefined) + ',' + a.indexOf(undefined) + ',' + a.join('-');"],
        &["var s = []; s[100000] = 'e'; s[3] = 'b'; var result = s.indexOf('e') + ',' + s.lastIndexOf('b') + ',' + s.join('').length;"],
        &["var t = { toString: function () { a[5] = 'late'; return 'T'; } }; \
           var a = [t]; a[9] = 'end'; var result = a.join();"],
        &["var result = [1, [2, [3]], null, undefined].toString() + [].concat([1], 2, [[3]]).length;"],
    ]);
}

#[test]
fn assigning_length_matches_node() {
    match_node(&[
        &["var a = [1, 2, 3, 4]; a.length = 2; var result = a.join() + a.length;"],
        &["var a = [1, 2]; a.length = 5; var result = a.length + ',' + (3 in a);"],
        &["var a = []; var result; try { a.length = 4294967296; } catch (e) { result = e.name; }"],
        &["var a = Object.freeze([1]); a.length = 0; var result = a.length;"],
        &["'use strict'; var a = Object.freeze([1]); var result; try { a.length = 0; } catch (e) { result = e.name; }"],
        &["var a = [1, 2, 3]; Object.defineProperty(a, 1, { configurable: false }); a.length = 0; var result = a.length;"],
    ]);
}

/// A length that isn't a number goes through ToNumber twice (ArraySetLength
/// steps 3-4), and the old length is read after that.
#[test]
fn assigning_a_converted_length_matches_node() {
    match_node(&[
        &["var a = [1, 2, 3]; a.length = '2'; var result = a.join() + a.length;"],
        &["var a = [1, 2, 3]; var result; try { a.length = 'x'; } catch (e) { result = e.name + a.length; }"],
        &["var a = [1, 2, 3]; var result; try { a.length = '1.5'; } catch (e) { result = e.name + a.length; }"],
        &["var a = [1, 2, 3]; a.length = true; var result = a.join() + a.length;"],
        &["var a = [1, 2, 3]; a.length = null; var result = a.length;"],
        &["var n = 0; var a = [1, 2, 3]; a.length = { valueOf: function () { n++; return 1; } }; var result = a.length + ',' + n;"],
        &["var a = [1, 2, 3]; a.length = { valueOf: function () { Object.freeze(a); return 0; } }; var result = a.length;"],
        &["var a = [1]; a.length = { valueOf: function () { a[4] = 'z'; return 2; } }; var result = a.length + ',' + (4 in a);"],
        &["var a = [1, 2, 3]; Object.defineProperty(a, 'length', { value: '1' }); var result = a.join() + a.length;"],
        &["var a = [1, 2]; var result; try { a.length = Symbol(); } catch (e) { result = e.name + a.length; }"],
        &["var a = [1, 2]; var result; try { a.length = { valueOf: function () { throw 7; } }; } catch (e) { result = e + ',' + a.length; }"],
    ]);
}
