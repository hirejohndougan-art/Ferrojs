//! `JSON.parse` and `JSON.stringify` (task 1.13i, D-127), checked against
//! Node.js, with and without GC stress.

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

/// Each case leaves a string in `result`.
const JSON_CASES: &[&[&str]] = &[
    &["var result = JSON.stringify(JSON.parse('{\"a\":[1,2,{\"b\":[true,false,null]}],\"s\":\"x\\\\u00e9\\\\n\",\"a\":3}'));"],
    &["var t = '['; for (var i = 0; i < 300; i++) t += '{\"k' + i + '\":[' + i + ',\"v' + i + '\"],\"same\":' + i + '},'; t += '0]'; var p = JSON.parse(t); var result = p.length + ',' + p[150].k150[1] + ',' + p[299].same + ',' + JSON.stringify(p).length;"],
    &["var log = []; var r = JSON.parse('{\"a\":{\"b\":1,\"c\":[2,3]},\"d\":4}', function (k, v) { log.push(k); if (k === 'b') return undefined; return typeof v === 'number' ? v * 10 : v; }); var result = log.join() + '|' + JSON.stringify(r);"],
    &["var r = JSON.parse('[1,[2,3],{\"x\":[4]}]', function (k, v) { if (Array.isArray(v) && v.length === 2) { this.extra = 1; } return v; }); var result = JSON.stringify(r);"],
    &["var r = JSON.parse('{\"a\":1,\"b\":2}', function (k, v) { if (k === 'a') { delete this.b; this.c = 3; } return v; }); var result = JSON.stringify(r);"],
    &["var r = JSON.parse('{\"a\":[1,2,3]}', function (k, v) { if (k === '0') { this.length = 1; } return v; }); var result = JSON.stringify(r);"],
    &["var result = JSON.stringify({ a: [1, { b: 2 }], c: 'x' }, null, 4) + JSON.stringify([], null, 2) + JSON.stringify({}, null, 2) + JSON.stringify([[]], null, '\\t');"],
    &["var order = []; var o = { get a() { order.push('a'); delete this.b; return 1; }, b: 2, c: 3 }; var result = JSON.stringify(o) + order.join();"],
    &["var o = { a: 1, b: { toJSON: function (k) { return { k: k, n: [this.x] }; }, x: 7 } }; var result = JSON.stringify(o, function (k, v) { return k === 'n' ? v.concat(8) : v; });"],
    &["var list = ['b', new String('a'), 1, new Number(2), {}, true, 'b']; var result = JSON.stringify({ a: 1, b: 2, 1: 'one', 2: 'two', true: 0 }, list);"],
    &["var calls = ''; var sp = new Number(3); sp.valueOf = function () { calls += 'v'; return 1; }; sp.toString = function () { calls += 's'; return 'zz'; }; var result = JSON.stringify([1], null, sp) + calls;"],
    &["var calls = ''; var n = new Number(5); n.valueOf = function () { calls += 'v'; return 6; }; var s = new String('q'); s.toString = function () { calls += 't'; return 'r'; }; var result = JSON.stringify([n, s]) + calls;"],
    &["var a = []; a[5] = 1; a.length = 8; var result = JSON.stringify(a) + JSON.stringify({ length: 2, 0: 'x' });"],
    &["var c = { a: { b: {} } }; c.a.b.back = c.a; var result; try { JSON.stringify(c); } catch (e) { result = e.name; }"],
    &["var result; try { JSON.stringify({ toJSON: function () { throw new RangeError('x'); } }); } catch (e) { result = e.name; }"],
    &["var result = ''; ['[', '{\"a\"}', '[1 2]', '\"\\\\ud800', '00', '-a', '1e', '1e+', '[,1]', '{\"a\":1 \"b\":2}', 'true false'].forEach(function (s) { try { JSON.parse(s); result += 'ok;'; } catch (e) { result += e.name + ';'; } });"],
    &["var result = JSON.stringify(JSON.parse('\"\\\\ud83d\\\\ude00\\\\udc00x\"')) + JSON.parse('\"\\\\ud83d\\\\ude00\"').length;"],
    &["var big = []; for (var i = 0; i < 1200; i++) big.push({ i: i, s: 'v' + i }); var t = JSON.stringify(big); var back = JSON.parse(t); var result = t.length + ',' + back[1199].s + ',' + (JSON.stringify(back) === t);"],
    &["var d = ''; for (var i = 0; i < 700; i++) d += '{\"a\":['; d += '1'; for (var j = 0; j < 700; j++) d += ']}'; var v = JSON.parse(d); var result = JSON.stringify(v).length + ',' + JSON.stringify(JSON.parse(d, function (k, x) { return x; })).length;"],
    &["var result = JSON.stringify({ s: Symbol('a'), f: function () {}, u: undefined, n: null }) + JSON.stringify([Symbol('a'), function () {}, undefined]);"],
    &["var r = JSON.parse('{\"1\":1,\"0\":0,\"b\":2,\"a\":3}'); var result = Object.keys(r).join() + JSON.stringify(r);"],
    &["var result = String(JSON.parse(' 1.5e3 ')) + JSON.parse('\"\"').length + JSON.parse('false') + JSON.parse('null') + JSON.stringify('\\u2028\\u2029');"],
];

#[test]
fn json_matches_node() {
    match_node(JSON_CASES);
}

#[test]
fn too_deep_nesting_is_a_range_error_not_a_crash() {
    // Deeper than MAX_DEPTH for the reviver walk and stringify; parsing
    // itself has no limit of its own.
    for src in [
        "var d = ''; for (var i = 0; i < 5000; i++) d += '['; for (var j = 0; j < 5000; j++) d += ']'; var v = JSON.parse(d); var result; try { JSON.stringify(v); } catch (e) { result = e.name; }",
        "var d = ''; for (var i = 0; i < 5000; i++) d += '['; for (var j = 0; j < 5000; j++) d += ']'; var result; try { JSON.parse(d, function (k, v) { return v; }); } catch (e) { result = e.name; }",
        "var v = []; for (var i = 0; i < 5000; i++) v = [v]; var result; try { JSON.stringify(v); } catch (e) { result = e.name; }",
        // Review round 1: nested calls from toJSON or a reviver share the
        // limit instead of each getting a fresh one.
        "function deep(n, leaf) { var a = leaf; for (var i = 0; i < n; i++) a = [a]; return a; } var c = 0; var leaf = { toJSON: function () { return ++c < 16 ? JSON.stringify(deep(1990, leaf)) : 1; } }; var result; try { JSON.stringify(deep(1990, leaf)); } catch (e) { result = e.name; }",
        "var t = ''; for (var i = 0; i < 1990; i++) t += '['; t += '1'; for (var j = 0; j < 1990; j++) t += ']'; var c = 0; function rev(k, v) { if (v === 1 && c++ < 64) JSON.parse(t, rev); return v; } var result; try { JSON.parse(t, rev); } catch (e) { result = e.name; }",
        // Review round 2: JSON levels and built-in re-entry together.
        "function deep(n, leaf) { var a = leaf; for (var i = 0; i < n; i++) a = [a]; return a; } var leaf = { toJSON: function () { return JSON.stringify(deep(5, leaf)); } }; var result; try { JSON.stringify(deep(5, leaf)); } catch (e) { result = e.name; }",
    ] {
        let got = run_scripts(&mut vm(false), &[src]);
        assert_eq!(got, "s:52,61,6e,67,65,45,72,72,6f,72", "{src}");
    }
}

#[test]
fn a_reviver_can_make_a_later_array_huge_without_aborting() {
    // Review round 1: the indices of a 2^32 - 1 long array aren't listed
    // up front; the walk is an ordinary interruptible loop. A small
    // heap and stack stop it quickly (the reviver call per index).
    let src = "var n = 0; var result; try { JSON.parse('[[0],[0]]', function (k, v) { if (k === '0' && Array.isArray(v)) this[1].length = 4294967295; if (++n > 3000) throw new Error('stop'); return v; }); } catch (e) { result = e.message; }";
    let got = run_scripts(&mut vm(false), &[src]);
    assert_eq!(got, "s:73,74,6f,70");
}

#[test]
fn json_functions_have_names_for_to_string() {
    let src = "var result = JSON.parse.toString() + JSON.stringify.toString();";
    let got = run_scripts(&mut vm(false), &[src]);
    let want: Vec<String> =
        "function parse() { [native code] }function stringify() { [native code] }"
            .encode_utf16()
            .map(|u| format!("{u:x}"))
            .collect();
    assert_eq!(got, format!("s:{}", want.join(",")));
}

#[test]
fn a_long_rope_is_measured_before_it_is_quoted() {
    // Review round 2: 2^26 control characters would quote to 6 * 2^26
    // units, past the longest string; a RangeError before any copy of
    // that size.
    let src = "var s = String.fromCharCode(1); while (s.length < (1 << 26)) s += s; var result; try { JSON.stringify(s); } catch (e) { result = e.name; }";
    let got = run_scripts(&mut vm(false), &[src]);
    assert_eq!(got, "s:52,61,6e,67,65,45,72,72,6f,72");
}
