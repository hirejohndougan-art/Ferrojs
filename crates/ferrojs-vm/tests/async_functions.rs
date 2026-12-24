//! Async functions and `await` (task 1.12g, D-100): scripts run, then
//! their jobs, on a VM with the heap verifier on and again under GC
//! stress. The expected logs come from Node.js (the job order is the
//! spec's).

use ferrojs_compiler::compile_script_source;
use ferrojs_core::gc::CxOptions;
use ferrojs_core::heap::HeapOptions;
use ferrojs_vm::interp::Outcome;
use ferrojs_vm::{Vm, VmOptions};

fn options(stress: bool) -> VmOptions {
    VmOptions {
        heap_size: 64 * ferrojs_core::cage::CHUNK_SIZE as u64,
        heap: HeapOptions {
            poison: true,
            verify: true,
        },
        cx: CxOptions { gc_stress: stress },
        stack_slots: 1 << 16,
    }
}

/// Runs `src`, then its jobs; global `log` afterwards.
fn run(vm: &mut Vm, src: &str) -> String {
    let f = compile_script_source(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    let base = vm.stack_top();
    let out = vm.run_script(&f).expect("loads");
    assert!(matches!(out, Outcome::Returned(_)), "{src}: {out:?}");
    let out = vm.run_jobs();
    assert!(matches!(out, Outcome::Returned(_)), "{src}: jobs: {out:?}");
    assert_eq!(vm.stack_top(), base, "the stack unwinds after the jobs");
    assert_eq!(vm.pending_jobs(), 0);
    let v = vm.global("log").expect("a log");
    String::from_utf16(&vm.string_units(v).expect("a string log")).unwrap()
}

const CASES: &[(&str, &str)] = &[
    // An anonymous async function that takes a name from its binding or
    // property is no constructor either (review of the 1.12g combine).
    (
        "var log = ''; var f = async function () {}; let g = async function () {}; var o = { p: async function () {}, async m() {} }; [f, g, o.p, o.m, f.bind()].forEach(function (h) { try { new h(); log += 'made'; } catch (e) { log += e.name[0]; } log += Object.prototype.hasOwnProperty.call(h, 'prototype') ? 'P' : '-'; }); try { class Z extends f {} log += 'made'; } catch (e) { log += e.name; } log += f.name + g.name + o.p.name;",
        "T-T-T-T-T-TypeErrorfgp",
    ),
    (
        "var log = ''; async function f(x) { log += 'a'; var y = await x; log += 'b' + y; return y + 1; } f(1).then(function (v) { log += 'r' + v; }); log += 's';",
        "asb1r2",
    ),
    (
        "var log = ''; async function f() { log += '1'; await null; log += '3'; await null; log += '5'; } f(); Promise.resolve().then(function () { log += '4'; }); log += '2';",
        "12345",
    ),
    (
        "var log = ''; async function f() { try { await Promise.reject(new TypeError()); } catch (e) { log += 'c' + e.name; } finally { log += 'f'; } return 'x'; } f().then(function (v) { log += v; });",
        "cTypeErrorfx",
    ),
    (
        "var log = ''; async function f() { throw new RangeError(); } var p = f(); log += typeof p.then; p.catch(function (e) { log += e.name; });",
        "functionRangeError",
    ),
    (
        "var log = ''; async function f(a = (function () { throw 7; })()) { log += 'body'; } f().catch(function (e) { log += 'rej' + e; }); log += 's';",
        "srej7",
    ),
    (
        "var log = ''; async function f() { await 1; throw new SyntaxError(); } f().then(null, function (e) { log += e.name; });",
        "SyntaxError",
    ),
    (
        "var log = ''; var g = async (n) => { var s = 0; for (var i = 0; i < n; i++) s += await i; return s; }; g(5).then(function (v) { log += v; });",
        "10",
    ),
    (
        "var log = ''; var o = { async m() { await null; return this === o; } }; o.m().then(function (v) { log += v; });",
        "true",
    ),
    (
        "var log = ''; function outer() { var g = async () => { await null; return this; }; return g(); } var t = { outer }; t.outer().then(function (v) { log += (v === t); });",
        "true",
    ),
    (
        "var log = ''; async function f() { return arguments.length + (await arguments[1]); } f(1, 2, 3).then(function (v) { log += v; });",
        "5",
    ),
    (
        "var log = ''; async function f() { return { then: function (r) { log += 'T'; r('v'); } }; } f().then(function (v) { log += v; }); Promise.resolve().then(function () { log += 'A'; });",
        "TAv",
    ),
    (
        "var log = ''; async function f() { var p = Promise.resolve(1); return p; } f().then(function (v) { log += v; }); Promise.resolve().then(function () { log += 'a'; }).then(function () { log += 'b'; }).then(function () { log += 'c'; });",
        "ab1c",
    ),
    (
        "var log = ''; async function f() { await { then: function (r) { log += 'T'; r(2); } }; log += 'after'; } f(); log += 's';",
        "sTafter",
    ),
    (
        "var log = ''; var p = Promise.resolve(); p.constructor = function () {}; async function f() { await p; log += 'x'; } f().then(function () { log += 'y'; });",
        "xy",
    ),
    (
        "var log = ''; var bad = Promise.resolve(); Object.defineProperty(bad, 'constructor', { get: function () { throw new TypeError(); } }); async function f() { try { await bad; } catch (e) { log += 'c' + e.name; } } f();",
        "cTypeError",
    ),
    (
        "var log = ''; async function f() { for (let i = 0; i < 3; i++) { let j = i; await null; log += j; } } f();",
        "012",
    ),
    (
        "var log = ''; async function f() { var x; [x = await 5] = []; return x; } f().then(function (v) { log += v; });",
        "5",
    ),
    (
        "var log = ''; async function f() { label: { await null; break label; } return 'l'; } f().then(function (v) { log += v; });",
        "l",
    ),
    (
        "var log = ''; async function f(n) { if (n === 0) return 0; return 1 + await f(n - 1); } f(50).then(function (v) { log += v; });",
        "50",
    ),
    (
        "var log = ''; async function f() {} log += Object.getPrototypeOf(f) === Object.getPrototypeOf(async function () {}); log += f.hasOwnProperty('prototype'); try { new f(); } catch (e) { log += e.name; } log += f.length + f.name;",
        "truefalseTypeError0f",
    ),
    (
        "var log = ''; async function f() {} var AF = Object.getPrototypeOf(f); log += AF[Symbol.toStringTag] + (AF.constructor.prototype === AF) + AF.constructor.name + (Object.getPrototypeOf(AF) === Object.getPrototypeOf(function () {}));",
        "AsyncFunctiontrueAsyncFunctiontrue",
    ),
    (
        "var log = ''; async function f() { var r = await new Promise(function (res) { res(await_val); }); return r; } var await_val = 'w'; f().then(function (v) { log += v; });",
        "w",
    ),
];

#[test]
fn async_functions_match_node() {
    for stress in [false, true] {
        for (src, want) in CASES {
            let mut vm = Vm::new(options(stress)).unwrap();
            assert_eq!(run(&mut vm, src), *want, "{src} (gc stress: {stress})");
        }
    }
}

#[test]
fn async_generators_are_unsupported() {
    assert!(compile_script_source("async function* g() {}").is_err());
}

#[test]
fn async_function_constructor_fails_cleanly() {
    let src = "var log = ''; async function f() {} var AF = Object.getPrototypeOf(f).constructor; try { AF('await 1'); } catch (e) { log += typeof e; }";
    let mut vm = Vm::new(options(false)).unwrap();
    assert_eq!(run(&mut vm, src), "undefined");
}

#[test]
fn many_pending_async_functions_survive_collection() {
    // 200 async functions suspended at once, each holding objects, under
    // GC stress; then resolved in order.
    let src = "var log = ''; var rs = []; async function f(i) { var o = { i: i }; var a = [o]; var v = await new Promise(function (r) { rs[i] = r; }); return a[0].i + v; } \
               var total = 0, done = 0; for (var i = 0; i < 200; i++) f(i).then(function (v) { total += v; if (++done === 200) log += total; }); \
               for (var i = 0; i < 200; i++) rs[i](1);";
    let mut vm = Vm::new(options(true)).unwrap();
    // sum(i + 1) for i in 0..200
    assert_eq!(run(&mut vm, src), "20100");
}

#[test]
fn a_settled_promise_is_never_settled_again_near_a_full_stack() {
    // Review of 1.12g: settling writes the state, then can fail catchably
    // (a full frame stack); the code catching it must not settle the
    // promise a second time. Async functions with 0..23 locals, each
    // called where the stack is nearly full: each promise settles once
    // (fulfilled, or rejected with the RangeError the full stack gives).
    let mut src = String::from("var log = ''; function rec(n, f) { try { return rec(n + 1, f); } catch (e) { return f(); } }\n");
    for k in 0..24 {
        let locals: String = (0..k).map(|i| format!("var v{i} = {i}; ")).collect();
        src += &format!("async function af{k}() {{ {locals}return 1; }}\n");
        src += &format!(
            "try {{ rec(0, af{k}).then(function () {{ log += '{k};'; }}, function (e) {{ if (e instanceof RangeError) log += '{k};'; }}); }} catch (e) {{}}\n"
        );
    }
    let f = compile_script_source(&src).unwrap();
    let mut vm = Vm::new(options(false)).unwrap();
    assert!(matches!(
        vm.run_script(&f).expect("loads"),
        Outcome::Returned(_)
    ));
    assert!(matches!(vm.run_jobs(), Outcome::Returned(_)));
    let v = vm.global("log").expect("a log");
    let want: String = (0..24).map(|k| format!("{k};")).collect();
    assert_eq!(
        String::from_utf16(&vm.string_units(v).unwrap()).unwrap(),
        want
    );
}

#[test]
fn a_resolve_that_fails_near_a_full_stack_changes_nothing() {
    // Review of 1.12g: resolving (or rejecting) near a full frame stack
    // either works or fails with a catchable error before anything is
    // written, so a later resolve still resumes the awaiting function.
    let mut src = String::from("var log = ''; function rec(n, f) { try { return rec(n + 1, f); } catch (e) { return f(); } }\n");
    for k in 0..24 {
        let locals: String = (0..k).map(|i| format!("var v{i} = {i}; ")).collect();
        src += &format!(
            "(function () {{ var res; var p = new Promise(function (r) {{ res = r; }}); \
             var mine = ''; async function w() {{ await p; mine += 'A'; }} w(); \
             function call() {{ {locals}try {{ res(0); }} catch (e) {{}} return 0; }} \
             try {{ rec(0, call); }} catch (e) {{}} res(1); \
             Promise.resolve().then(function () {{}}).then(function () {{}}).then(function () {{ log += mine; }}); }})();\n"
        );
    }
    let f = compile_script_source(&src).unwrap();
    for stress in [false, true] {
        let mut vm = Vm::new(options(stress)).unwrap();
        assert!(matches!(
            vm.run_script(&f).expect("loads"),
            Outcome::Returned(_)
        ));
        assert!(matches!(vm.run_jobs(), Outcome::Returned(_)));
        let v = vm.global("log").expect("a log");
        let log = String::from_utf16(&vm.string_units(v).unwrap()).unwrap();
        assert_eq!(log, "A".repeat(24), "gc stress: {stress}");
    }
}

#[test]
fn async_functions_with_the_other_lanes_under_gc_stress() {
    // `tests/diff/async/async-combined.js` (classes, mapped arguments,
    // `bind`, generators, Array callbacks): the differential test compares
    // its output with Node's; here it must not depend on when the
    // collector runs.
    let src = format!(
        "var log = ''; function print(s) {{ log += s + '\\n'; }}\n{}",
        include_str!("../../../tests/diff/async/async-combined.js")
    );
    let plain = run(&mut Vm::new(options(false)).unwrap(), &src);
    assert_eq!(plain.lines().count(), 34, "{plain}");
    assert_eq!(run(&mut Vm::new(options(true)).unwrap(), &src), plain);
}
