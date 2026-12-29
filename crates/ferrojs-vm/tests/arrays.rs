//! Array literals, spread and rest parameters (task 1.12b, D-080): every
//! case gives Node's result, with the heap verifier on and again under GC
//! stress.

use std::sync::atomic::Ordering;

use ferrojs_bytecode::ErrorKind;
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

/// Renders an array: its length, then each index (`-` for a hole).
const D: &str = "function d(a) { let s = a.length + ':'; \
    for (let i = 0; i < a.length; i++) s += (i in a ? a[i] : '-') + ';'; return s; }";

const LITERALS: &[&[&str]] = &[
    &[D, "var result = d([]);"],
    &[D, "var result = d([1, 'b', null, undefined, true, 2.5]);"],
    &[D, "var result = d([1, , 3]) + d([,]) + d([, , ]) + d([1, , ]) + d([, 1]);"],
    &[D, "var a = [[1, 2], [3, [4]]]; var result = d(a[0]) + d(a[1][1]) + a.length;"],
    &["var result = typeof [] + ([] === []) + ('length' in []) + (0 in [,]) + (0 in [1]);"],
    &[D, "var a = [1, 2, 3]; a[5] = 6; a[1] = 'x'; delete a[0]; var result = d(a);"],
    &[D, "var a = [1]; var result = delete a.length; result = result + d(a);"],
    &["'use strict'; var a = [1]; delete a.length;"],
    // Evaluation order, and elements read before a later one changes them.
    &[D, "var s = ''; function t(x) { s += x; return x; } var a = [t(1), t(2), , ...[t(3)], t(4)]; var result = s + d(a);"],
    &[D, "function f(x) { return [x, x = 2, x, x++, x]; } var result = d(f(1));"],
    &[D, "function f() { let x = [1]; x = [x, x]; return x; } var a = f(); var result = d(a[0]) + (a[0] === a[1]);"],
    // An array as a prototype: its `length` is inherited.
    &["function P() {} P.prototype = [1, 2]; var o = new P(); var result = o.length + '' + ('length' in o) + o[1] + (0 in o);"],
    &["function P() {} P.prototype = [1, 2]; var o = new P(); o.length = 7; var result = o.length + '' + P.prototype.length;"],
    // A throw half way leaves the target as it was.
    &["function f() { let x = 1; try { x = [1, y]; } catch (e) { return x; } } var result = f();"],
    &[D, "function f(n) { let s = ''; for (let i = 0; i < n; i++) { const a = [i, , i * 2]; s += d(a); } return s; } var result = f(3);"],
    &[D, "var a = [0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19]; var result = d(a);"],
];

const SPREAD: &[&[&str]] = &[
    &[D, "var a = [1, 2]; var result = d([...a, 3, ...a, ...[], ...'']);"],
    &[D, "var a = [1, , 3]; var b = [...a]; var result = d(b) + (1 in b);"],
    &[D, "var result = d([...'aé€😀z']);"],
    &["var p = '😀'; var s = p[0] + 'x' + p + p[1]; var a = [...s]; var result = a.length + a[0] + a[1] + a[2] + a[3];"],
    &[D, "var s = 'abcdefgh'; s += 'ijklmnop'; s += 'qrstuvwx'; var result = d([...s]);"],
    &["[...undefined];"],
    &["[...null];"],
    &["[...1];"],
    &["[...{}];"],
    &["[...{ length: 1, 0: 1 }];"],
    &["[...function () {}];"],
    &["function f() {} f(...1);"],
    &["function f() {} new f(...{});"],
    // Calls.
    &["function f(a, b, c) { return a + '|' + b + '|' + c; } var result = f(...[1, 2, 3]) + f(...[1]) + f(0, ...'ab') + f(...[], 7) + f(...[1, 2, 3, 4, 5]);"],
    &["var o = { v: 5, m(a, b) { return this.v + a + b; } }; var result = o.m(...[1, 2]) + o['m'](1, ...[7]);"],
    &["function P(a, b) { this.x = a + b; this.t = new.target === P; } var p = new P(...[1, 2]); var result = p.x + '' + p.t + (p instanceof P);"],
    &["function P() { return 5; } function Q(o) { return o; } var o = { k: 1 }; var result = typeof new P(...[]) + (new Q(...[o]) === o);"],
    &["var s = ''; function t(x) { s += x; return x; } function f() { s += 'c'; } (t('f'), f)(t(1), ...[t(2)], t(3)); var result = s;"],
    // Spread is iterated before later arguments run.
    &["var a = [1, 2]; function f(x, y, z) { return x + y + z; } var result = f(...a, (a[0] = 100, 5));"],
    &["undefined(...[1]);"],
    &["var o = {}; o.x(...[1]);"],
    &["var s = ''; try { undefined(...[s += 'evaluated']); } catch (e) { s += e.name; } var result = s;"],
    &["new (() => 1)(...[]);"],
    &["var e = new Error(...['m', { cause: 7 }]); var result = e.message + e.cause;"],
    &["var result = String(...[12, 13]) + String(...[]);"],
    // Proper tail calls keep the arguments (Node has none, so few).
    &["'use strict'; function f(n, acc) { return n === 0 ? acc : f(...[n - 1, acc + n]); } var result = f(100, 0);"],
    &["'use strict'; var o = { k: 3, g(x) { return this.k * x; } }; function f(a) { return o.g(...a); } var result = f([5]);"],
    &["function f(...a) { return a.length; } var b = []; for (var i = 0; i < 300; i++) b[i] = i; var result = f(...b, ...b);"],
];

const REST: &[&[&str]] = &[
    &[D, "function f(...r) { return d(r); } var result = f() + f(1) + f(1, 2, 3) + f(undefined);"],
    &[D, "function f(a, b, ...r) { return a + '/' + b + '/' + d(r); } var result = f() + f(1) + f(1, 2) + f(1, 2, 3, 4);"],
    &["var result = '' + (function (...r) {}).length + (function (a, ...r) {}).length + (function (a, b = 1, c, ...r) {}).length + ((a, b, ...c) => 1).length;"],
    &[D, "var f = (...r) => d(r); var g = (a, ...r) => { return a + d(r); }; var result = f(1, 2) + g(1, 2);"],
    // Captured, assigned, shadowed.
    &[D, "function f(...r) { return () => { r[0] = 9; return r; }; } var g = f(1, 2); var result = d(g()) + (g() === g());"],
    &[D, "function f(...r) { r = [...r, 1]; return d(r); } var result = f(5);"],
    &[D, "function f(...r) { var r; return d(r); } var result = f(5);"],
    &[D, "function f(...r) { var r = 3; return r; } var result = f(5);"],
    &["function f(...r) { function r() {} return typeof r; } var result = f(5);"],
    &["function f(...r) { return r; } var result = f(1) === f(1);"],
    // With default values: the rest parameter is bound last.
    &[D, "function f(a = 1, b = a + 1, ...r) { return a + b + d(r); } var result = f() + f(5) + f(5, undefined, 7) + f(1, 2, 3, 4);"],
    &["function f(a = r, ...r) { return a; } f();"],
    &["function f(a = r, ...r) { return a; } var result = f(3, 4);"],
    &["function f(a = () => r, ...r) { return a()[0]; } var result = f(undefined, 4);"],
    &["function f(a = (() => r)(), ...r) { return a; } f();"],
    &[D, "function f(a = 2, ...r) { return () => a + d(r); } var result = f(undefined, 1)();"],
    // Methods, constructors, setters keep one parameter, recursion.
    &[D, "var o = { m(...r) { return d(r); }, set s(v) { this.t = [v]; } }; o.s = 4; var result = o.m(1, 2) + d(o.t);"],
    &[D, "function P(...r) { this.r = r; } var result = d(new P(1, 2).r) + d(new P(...'ab').r);"],
    &["function f(n, ...r) { return n === 0 ? r.length : f(n - 1, ...r, n); } var result = f(30);"],
    &["'use strict'; function f(n, ...r) { if (n === 0) return r[0]; return f(n - 1, ...r); } var result = f(50, 'kept', 2);"],
    &[D, "function f(a, ...r) { a = 5; return a + d(r); } var result = f(1, 2);"],
];

/// Setting or defining an array's `length` to a value that is not a
/// number: ArraySetLength converts it with ToUint32 and ToNumber (so an
/// object's `valueOf` runs twice), before it reads the old length.
const LENGTH_CONVERSIONS: &[&[&str]] = &[
    &[D, "var a = [1, 2, 3, 4]; a.length = '2'; var result = d(a);"],
    &[D, "var a = [1, 2, 3]; a.length = true; var s = d(a); a.length = null; var result = s + d(a);"],
    &[D, "var a = [1, 2, 3, 4]; a.length = ' 0x3 '; var s = d(a); a.length = [2]; s += d(a); a.length = new String('1'); var result = s + d(a);"],
    &["var a = [1]; a.length = '-0'; var result = Object.is(a.length, 0) + '' + a.length;"],
    &["var n = 0; var v = { valueOf: function () { n++; return 2; } }; var a = [1, 2, 3]; a.length = v; var result = a.length + ':' + n;"],
    &["var n = 0; var v = { valueOf: function () { n++; return 2; } }; var a = [1, 2, 3]; Object.defineProperty(a, 'length', { value: v }); var result = a.length + ':' + n;"],
    &["var log = ''; var v = { toString: function () { log += 's'; return '1'; }, valueOf: undefined }; var a = [5, 6]; a.length = v; var result = a.length + log;"],
    &["var r = ''; var vals = [undefined, '1.5', '-1', 'abc', '4294967296', NaN, {}, [1, 2], '1_0']; \
       for (var i = 0; i < vals.length; i++) { var a = [1]; try { a.length = vals[i]; r += 'ok'; } catch (e) { r += e.name[0]; } r += a.length; } var result = r;"],
    &["var r = ''; var vals = ['', ' ', '0b11', '0o7', '4294967295']; \
       for (var i = 0; i < vals.length; i++) { var a = [1]; a.length = vals[i]; r += a.length + ','; } var result = r;"],
    &["var result; try { [1].length = Symbol('s'); } catch (e) { result = e.name; }"],
    &["var result; try { [1].length = { valueOf: function () { throw 7; } }; } catch (e) { result = e; }"],
    &["var result; try { [1].length = { valueOf: function () { return {}; }, toString: function () { return {}; } }; } catch (e) { result = e.name; }"],
    &["var result; try { Object.defineProperty([1], 'length', { value: 'x' }); } catch (e) { result = e.name; }"],
    // The conversion runs script that changes the array first.
    &[D, "var a = [1, 2, 3, 4, 5]; a.length = { valueOf: function () { a.length = 1; return 3; } }; var result = d(a);"],
    &[D, "var a = [1, 2]; a.length = { valueOf: function () { a.push(9, 9, 9); return 3; } }; var result = d(a);"],
    &[D, "var a = [1, 2, 3]; a.length = { valueOf: function () { Object.defineProperty(a, 'length', { writable: false }); return 1; } }; var result = d(a);"],
    &["'use strict'; var a = [1, 2, 3]; var result; \
       try { a.length = { valueOf: function () { Object.defineProperty(a, 'length', { writable: false }); return 1; } }; } catch (e) { result = e.name + a.length; }"],
    // A frozen array refuses before converting.
    &["'use strict'; var a = Object.freeze([1, 2]); var n = 0; var result; \
       try { a.length = { valueOf: function () { n++; return 0; } }; } catch (e) { result = e.name + n + a.length; }"],
    &["var a = [1, 2, 3]; Object.defineProperty(a, 'length', { writable: false }); var ok = Object.defineProperty(a, 'length', { value: '3' }) === a; var result; \
       try { Object.defineProperty(a, 'length', { value: '2' }); } catch (e) { result = ok + e.name; }"],
    &[D, "var a = [1, 2, 3]; Object.defineProperty(a, 1, { value: 2, configurable: false }); a.length = '0'; var result = d(a);"],
    // Garbage made during the conversion (under GC stress).
    &[D, "var a = [1, 2, 3, 4]; a.length = { valueOf: function () { var t = []; for (var i = 0; i < 20; i++) t.push({ i: i }); return t.length - 18; } }; var result = d(a);"],
];

#[test]
fn length_conversions_match_node() {
    match_node(LENGTH_CONVERSIONS);
}

#[test]
fn array_literals_match_node() {
    match_node(LITERALS);
}

#[test]
fn spread_matches_node() {
    match_node(SPREAD);
}

#[test]
fn rest_parameters_match_node() {
    match_node(REST);
}

#[test]
fn spread_tail_calls_keep_the_stack_flat() {
    let mut vm = vm(false);
    let got = run(
        &mut vm,
        &["'use strict'; function f(n, ...r) { return n === 0 ? r.length : f(...[n - 1, ...r]); } \
           var result = f(100000, 1, 2);"],
    );
    assert_eq!(got, format!("n:{:016x}", 2f64.to_bits()));
}

#[test]
fn too_many_spread_arguments_are_a_range_error() {
    let mut vm = vm(false);
    let src = "function f() {} var a = []; for (var i = 0; i < 70000; i++) a[i] = i; var s = '';\
        try { f(...a); } catch (e) { s += e.name; } \
        try { new f(...a); } catch (e) { s += e.name; } var result = s;";
    let want = "RangeErrorRangeError";
    let units: Vec<String> = want.encode_utf16().map(|u| format!("{u:x}")).collect();
    assert_eq!(run(&mut vm, &[src]), format!("s:{}", units.join(",")));
}

#[test]
fn array_prototype_names_fail_cleanly_until_they_exist() {
    // `flat`, `flatMap` and `copyWithin` come later (1.13f and 1.13g
    // added the rest); until then reading one must not answer
    // `undefined`.
    for name in ["flat", "flatMap", "copyWithin"] {
        for base in [
            "[]",
            "(function () { function P() {} P.prototype = []; return new P(); })()",
        ] {
            let mut vm = vm(false);
            let f = compile_script_source(&format!("var result = {base}.{name};")).unwrap();
            match vm.run_script(&f).unwrap() {
                Outcome::Threw(v, None) => assert!(v.is_undefined(), "{name}"),
                other => panic!("{name}: {other:?}"),
            }
        }
    }
}

#[test]
fn a_long_spread_can_be_interrupted() {
    // The flag is only looked at inside the loop: the script itself has no
    // call or back edge between the array and the end.
    let mut vm = vm(false);
    let setup = "var a = []; for (var i = 0; i < 5000; i++) a[i] = 0;";
    assert_eq!(run(&mut vm, &[setup]), "no result");
    let f = compile_script_source("var b = [...a];").unwrap();
    vm.interrupt.store(true, Ordering::Relaxed);
    assert_eq!(vm.run_script(&f).unwrap(), Outcome::Terminated);
    vm.interrupt.store(false, Ordering::Relaxed);
    assert_eq!(run(&mut vm, &["var result = [...a].length;"]), {
        format!("n:{:016x}", 5000f64.to_bits())
    });
}

#[test]
fn a_value_that_is_not_iterable_reports_its_kind() {
    let mut vm = vm(false);
    let f = compile_script_source("[...1];").unwrap();
    assert!(matches!(
        vm.run_script(&f).unwrap(),
        Outcome::Threw(_, Some(ErrorKind::NotIterable))
    ));
}

/// Bytecode the compiler wouldn't make: a spread call whose argument array
/// is billions of holes long is a RangeError before anything is copied
/// (a TypeError for a callee that can't be called at all).
#[test]
fn a_huge_spread_argument_array_is_refused_early() {
    use ferrojs_bytecode::{Assembler, Count, Reg};
    for callable in [false, true] {
        let mut f = compile_script_source("var r = String;").unwrap();
        let mut asm = Assembler::new();
        asm.new_array(Reg(0), Count(0));
        asm.array_elide(Reg(0), Count(i32::MAX as u32));
        asm.array_elide(Reg(0), Count(i32::MAX as u32));
        if callable {
            let name = f
                .constants
                .iter()
                .position(|c| *c == ferrojs_compiler::Constant::String("String".into()));
            let name = name.expect("the script names String") as u32;
            asm.load_name(Reg(1), ferrojs_bytecode::Const(name));
        } else {
            asm.load_undefined(Reg(1));
        }
        asm.call_spread(Reg(2), Reg(1), Reg(1), Reg(0));
        asm.ret(Reg(2));
        f.code = asm.finish().unwrap();
        f.registers = 3;
        let want = if callable {
            ErrorKind::StackOverflow
        } else {
            ErrorKind::NotCallable
        };
        match vm(false).run_script(&f).unwrap() {
            Outcome::Threw(_, Some(kind)) => assert_eq!(kind, want),
            other => panic!("{other:?}"),
        }
    }
}
