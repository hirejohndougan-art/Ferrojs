//! String functions and methods (task 1.13e, D-076), checked against
//! Node.js.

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
const STRING_METHOD_CASES: &[&[&str]] = &[
    &["var s = 'Hello, World'; var result = s.charAt(1) + s.charCodeAt(1) + s.at(-1) + s.indexOf('o', 5) + s.lastIndexOf('o') + s.slice(-5, -1) + s.substring(5, 2) + s.substr(-5, 3);"],
    &["var p = 'a,,b,'.split(','); var q = 'abc'.split(''); var r = 'x-y-z'.split('-', 2); var result = p.length + p[3] + q.length + q[2] + r.length + r[1] + 'ab'.split().length;"],
    &["var result = '[' + ' \\t x \\n'.trim() + '][' + ' x '.trimStart() + '][' + ' x '.trimEnd() + ']' + (String.prototype.trimLeft === String.prototype.trimStart);"],
    &["var result = 'ÀbÇ ß ﬁ'.toUpperCase() + 'ÀBÇ İ'.toLowerCase() + 'ΌΣΟΣ ΑΣ.'.toLowerCase();"],
    &["var result = '5'.padStart(3, '0') + 'abc'.padEnd(6, '12') + 'x'.padEnd(3) + '|' + 'ab'.repeat(3) + 'ab'.repeat(0);"],
    &["var result; try { 'a'.repeat(-1); } catch (e) { result = e.name; }"],
    &["var result = '' + 'Hello'.includes('ell') + 'Hello'.startsWith('He') + 'Hello'.endsWith('lo') + 'Hello'.startsWith('l', 2) + 'Hello'.endsWith('He', 2);"],
    &["var m = {}; m[Symbol.match] = true; var result; try { 'a'.startsWith(m); } catch (e) { result = e.name; }"],
    &["var result = 'a'.concat('b', 1, null) + String.fromCharCode(72, 105) + String.fromCodePoint(128512).length + '😀'.codePointAt(0);"],
    &["var result; try { String.fromCodePoint(-1); } catch (e) { result = e.name; }"],
    &["var sep = {}; sep[Symbol.split] = function (s, l) { return 'c' + s + l; }; var result = 'x-y'.split(sep, 3);"],
    &["var o = { toString: function () { return 'a' + '-b-c'; } }; var parts = 'q'.split.length + ''; var result = parts + String(Object('x-y').split('-').length);"],
    &["var big = ''; for (var i = 0; i < 100; i++) big += String.fromCharCode(97 + i % 26) + ' '; var w = big.split(' '); var result = w.length + w[99] + big.toUpperCase().slice(0, 9) + big.trim().length + big.indexOf('z');"],
    // Review round 1.
    &["var S = String.fromCharCode; var result = ('A' + S(0x301) + S(0x3A3)).toLowerCase().charCodeAt(2) + ',' + S(0x391, 0x3A3, 0x301, 0x391).toLowerCase().charCodeAt(1) + ',' + S(0x1C5, 0x3A3).toLowerCase().charCodeAt(1) + ',' + S(0x85).trim().length;"],
    &["var s = 'x'.repeat(20000); var n = 0; for (var i = 0; i < 20000; i++) n += s.charCodeAt(i) + s.at(i).length; var result = n + s.codePointAt(5) + String(s.charAt(-1).length);"],
    &["var h = 'a'.repeat(5000); var result = h.indexOf('a'.repeat(2000) + 'b') + ',' + h.lastIndexOf('a'.repeat(3)) + ',' + 'abcabcab'.lastIndexOf('cab', 4) + ',' + 'abcabcab'.indexOf('bcab', 2) + ',' + h.includes('aab');"],
    &["var result = String.fromCharCode(0x3A3).repeat(3000).toLowerCase().charCodeAt(2999);"],
    // Review round 2.
    &["var s = ''; for (var i = 0; i < 3000; i++) s += String.fromCharCode(97 + i % 3); var n = 0; for (var j = 0; j < 3000; j++) n += s.charCodeAt(j) + s.slice(j, j + 2).length + s.indexOf('c', j) + (s.startsWith('ab', j) ? 1 : 0) + (s.endsWith('ca', j) ? 1 : 0) + (s.includes('bca', j) ? 1 : 0); var result = n + s.substring(5, 2) + s.substr(-4, 2) + s.indexOf('abcabca', 100);"],
    &["var log = ''; var p = { valueOf: function () { log += 'p'; return 1; } }; var q = { toString: function () { log += 'q'; return 'b'; } }; var r = 'abc'.slice(p, 2) + 'abc'.indexOf(q, p) + 'abc'.startsWith(q, p) + 'abc'.substr(p, p); var result = r + log;"],
    // Review round 3.
    &["var s = 'x'.repeat(200) + 'ab' + 'x'.repeat(100) + 'abcde'; var r = ''; for (var p = 0; p < 320; p += 7) r += s.indexOf('ab', p) + ',' + s.indexOf('abcde', p) + ',' + s.includes('xab', p) + ';'; var result = r + s.slice(10, 150).length + s.substring(300).length;"],
];

#[test]
fn string_methods_match_node() {
    match_node(STRING_METHOD_CASES);
}
