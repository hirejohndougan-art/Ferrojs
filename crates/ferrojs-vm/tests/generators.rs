//! Generators (task 1.12f, D-097): every case gives Node's result, with
//! the heap verifier on and again under GC stress.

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

/// Drains `it` with `next()`, joining the values.
const ALL: &str = "function all(it) { let s = '', r; while (!(r = it.next()).done) s += r.value + ','; return s + '|' + r.value; }";

/// An iterable that logs what is done to it into `log`; `next` gives
/// 1..n, then is done; `return` and `throw` are logged.
const IT: &str = "var log = ''; function mk(n, noThrow, noReturn) { var i = 0; var o = { [Symbol.iterator]() { log += 'i'; return this; }, \
    next(v) { log += 'n' + v; i++; return i > n ? { done: true, value: 'end' } : { value: i, done: false }; } }; \
    if (!noReturn) o.return = function (v) { log += 'r' + v; return { done: true, value: 'ret' }; }; \
    if (!noThrow) o.throw = function (v) { log += 't' + v; return { done: false, value: 'thr' }; }; return o; }";

const BASICS: &[&[&str]] = &[
    &[ALL, "function* g() { yield 1; yield 2; return 3; } var result = all(g());"],
    &[ALL, "function* g() {} var result = all(g());"],
    &[ALL, "function* g(a, b = a + 1, ...r) { yield a; yield b; yield r.length; } var result = all(g(1, undefined, 7, 8));"],
    &["function* g() { var x = yield 1; var y = yield x + 1; return x + y; } var it = g(); it.next('lost'); it.next(10); var result = it.next(20).value;"],
    &["function* g() { yield 1; } var it = g(); it.next(); it.next(); var r = it.next(); var result = r.value + ',' + r.done;"],
    &["function* g() { return 5; } var it = g(); var a = it.next(); var b = it.next(); var result = a.value + ',' + a.done + ',' + b.value + ',' + b.done;"],
    &["function* g() { throw new RangeError('x'); } var it = g(); try { it.next(); } catch (e) { var result = (e instanceof RangeError) + ',' + it.next().done; }"],
    // Parameters run at the call, the body at the first `next`.
    &["var log = ''; function* g(a = log += 'p') { log += 'b'; } var it = g(); log += 'c'; it.next(); var result = log;"],
    &["function* g(a = (() => { throw new TypeError(); })()) {} try { g(); } catch (e) { var result = e instanceof TypeError; }"],
    &["function* g() { var n = 0; while (true) n += yield n; } var it = g(); it.next(); it.next(1); it.next(2); var result = it.next(3).value;"],
    // Closures see the generator's bindings across suspensions.
    &["function* g() { let x = 1; const f = () => x; yield f; x = 2; yield f; } var it = g(); var f1 = it.next().value; var a = f1(); it.next(); var result = a + ',' + f1();"],
    &["function* g() { for (let i = 0; i < 3; i++) yield () => i; } var it = g(); var fs = [it.next().value, it.next().value, it.next().value]; var result = fs[0]() + fs[1]() + fs[2]();"],
    // `yield` in expressions keeps evaluation order.
    &["function* g() { var a = 1; return a + (yield a) + a; } var it = g(); it.next(); var result = it.next(10).value;"],
    &["function* g() { var o = { x: yield 1, y: yield 2 }; return o.x + o.y; } var it = g(); it.next(); it.next(3); var result = it.next(4).value;"],
    &["function f(a, b) { return a * b; } function* g() { return f(yield, yield); } var it = g(); it.next(); it.next(6); var result = it.next(7).value;"],
    &["function* g() { yield yield 1; } var it = g(); it.next(); var result = it.next(5).value;"],
    &["function* g() { var a = [yield 1, ...(yield 2)]; return a.length; } var it = g(); it.next(); it.next(0); var result = it.next([1, 2, 3]).value;"],
    // `this` and `arguments`.
    &["function* g() { yield this; } var o = { g }; var result = o.g().next().value === o;"],
    &["function* g() { yield this; } var result = g().next().value === this;"],
    &["function* g() { 'use strict'; yield this; } var result = g().next().value;"],
    &["function* g(a) { a = 5; yield arguments[0]; yield arguments.length; } var it = g(1, 2); var result = it.next().value + ',' + it.next().value;"],
    &["function* g() { yield (() => this)(); } var o = { g }; var result = o.g().next().value === o;"],
    // Methods and expressions.
    &["var o = { *m(a) { yield a * 2; } }; var result = o.m(21).next().value;"],
    &["var o = { *['m' + 1]() { yield 1; } }; var result = o.m1().next().value;"],
    &["var g = function* h(n) { if (n) yield* h(n - 1); yield n; }; var s = ''; for (var it = g(3), r; !(r = it.next()).done;) s += r.value; var result = s;"],
    &["function* g() { yield 1; yield 2; } var result = [...g(), ...g()].length;"],
    &["function* g() { yield 1; yield 2; yield 3; } var [a, , b] = g(); var result = a + b;"],
    &["function* g(n) { for (var i = 0; i < n; i++) yield i; } var s = 0; for (var it = g(10000), r; !(r = it.next()).done;) s += r.value; var result = s;"],
];

const ABRUPT: &[&[&str]] = &[
    &["function* g() { yield 1; } var it = g(); var r = it.return(7); var result = r.value + ',' + r.done + ',' + it.next().done;"],
    &["var log = ''; function* g() { log += 'b'; yield 1; } var it = g(); try { it.throw(new TypeError()); } catch (e) { log += e.constructor.name; } it.next(); var result = log;"],
    &["function* g() { try { yield 1; yield 2; } finally { yield 'f'; } } var it = g(); it.next(); var a = it.return(9); var b = it.next(); var c = it.next(); var result = a.value + a.done + b.value + b.done + c.done;"],
    &["function* g() { try { yield 1; } finally { return 'override'; } } var it = g(); it.next(); var result = it.return(1).value;"],
    &["function* g() { try { yield 1; } catch (e) { yield 'c' + e; } finally { yield 'f'; } } var it = g(); it.next(); var a = it.throw('x').value; var b = it.next().value; var result = a + b + it.next().done;"],
    &["var log = ''; function* g() { try { try { yield 1; } finally { log += 'a'; } } finally { log += 'b'; } } var it = g(); it.next(); it.return(); var result = log;"],
    &["function* g() { while (true) { try { yield 1; } catch (e) { break; } } return 'out'; } var it = g(); it.next(); var result = it.throw().value;"],
    &["function* g() { yield 1; } var it = g(); it.next(); try { it.throw(42); } catch (e) { var result = e + ',' + it.next().done; }"],
    &["function* g() { yield 1; } var it = g(); it.next(); it.next(); try { it.throw(3); } catch (e) { var result = e; }"],
    &["function* g() { yield 1; } var it = g(); it.next(); it.next(); var result = it.return(4).value;"],
    // A running generator can't be resumed.
    &["var it; function* g() { yield it.next(); } it = g(); try { it.next(); } catch (e) { var result = (e instanceof TypeError) + ',' + it.next().done; }"],
    &["var it; function* g() { try { it.return(); } catch (e) { yield e.constructor.name; } } it = g(); var result = it.next().value;"],
    // Destructuring closes the generator: its finally runs.
    &["var log = ''; function* g() { try { yield 1; yield 2; } finally { log += 'f'; } } var [a] = g(); var result = a + log;"],
    &["var log = ''; function* g() { try { yield 1; } finally { log += 'f'; throw new SyntaxError(); } } try { var [a] = g(); } catch (e) { var result = e.constructor.name + log; }"],
    // A `return` resume inside an array pattern closes its iterator,
    // innermost first; a `throw` resume closes it through the handler.
    &[IT, "function* g() { var x, y; [x = yield 1] = mk(0); } var it = g(); it.next(); var r = it.return(5); var result = r.value + log;"],
    &[IT, "function* g() { var x, y; [[x = yield* [1]], y] = [mk(0), 2]; } var it = g(); it.next(); var r = it.return(5); var result = r.value + log;"],
    &[IT, "function* g() { var x; [x = yield 1] = mk(0); } var it = g(); it.next(); try { it.throw(5); } catch (e) { var result = e + log; }"],
    &[IT, "function* g() { var x; try { [x = yield 1] = mk(0); } finally { log += 'f'; } } var it = g(); it.next(); var result = it.return(6).value + log;"],
    &["var n = 0; var inner = { [Symbol.iterator]() { return this; }, next() { return { done: false }; }, return() { n++; throw new RangeError(); } }; \
       var outer = { [Symbol.iterator]() { return this; }, next() { return { done: false, value: inner }; }, return() { n += 10; return {}; } }; \
       function* g() { var x; [[x = yield]] = outer; } var it = g(); it.next(); try { it.return(); } catch (e) { var result = e.constructor.name + n; }"],
];

const DELEGATION: &[&[&str]] = &[
    &[ALL, "function* inner() { yield 1; return 'r'; } function* g() { var x = yield* inner(); yield x; } var result = all(g());"],
    &[ALL, "function* g() { yield* [1, 2]; yield* []; } var result = all(g());"],
    &[IT, ALL, "function* g() { var v = yield* mk(2); yield v; } var result = all(g()) + log;"],
    &[IT, "function* g() { yield* mk(3); } var it = g(); it.next('a'); it.next('b'); var r = it.return('c'); var result = r.value + r.done + log + it.next().done;"],
    &[IT, "function* g() { yield* mk(3, false, true); } var it = g(); it.next(); var r = it.return('c'); var result = r.value + r.done + log;"],
    &[IT, "function* g() { yield* mk(3); } var it = g(); it.next(); var r = it.throw('e'); var result = r.value + r.done + log;"],
    &[IT, "function* g() { yield* mk(3, true); } var it = g(); it.next(); try { it.throw('e'); } catch (e) { var result = e.constructor.name + log + it.next().done; }"],
    &[IT, "function* g() { yield* mk(3, true, true); } var it = g(); it.next(); try { it.throw('e'); } catch (e) { var result = e.constructor.name + log; }"],
    // The inner result object is yielded as it is.
    &["var res = { done: false, value: 1, extra: 'x' }; var inner = { [Symbol.iterator]() { return this; }, next() { return res; } }; function* g() { yield* inner; } var result = g().next() === res;"],
    &["var inner = { [Symbol.iterator]() { return this; }, next() { return 1; } }; function* g() { yield* inner; } try { g().next(); } catch (e) { var result = e.constructor.name; }"],
    &["function* g() { yield* 5; } try { g().next(); } catch (e) { var result = e.constructor.name; }"],
    &["var inner = { [Symbol.iterator]() { return this; }, next() { return { done: false }; }, return() { return 3; } }; function* g() { yield* inner; } var it = g(); it.next(); try { it.return(); } catch (e) { var result = e.constructor.name; }"],
    &["var inner = { [Symbol.iterator]() { return this; }, next() { return { done: false }; }, throw: 5 }; function* g() { yield* inner; } var it = g(); it.next(); try { it.throw(); } catch (e) { var result = e.constructor.name; }"],
    &["var log = ''; var inner = { [Symbol.iterator]() { return this; }, next() { return { get done() { log += 'd'; return false; }, get value() { log += 'v'; } }; } }; function* g() { yield* inner; } g().next(); var result = log;"],
    &["function* inner() { try { yield 1; } finally { yield 'cleanup'; } } function* g() { try { yield* inner(); } finally { yield 'outer'; } } var it = g(); it.next(); var a = it.return('x'); var b = it.next(); var c = it.next(); var result = a.value + b.value + c.value + c.done;"],
];

const OBJECTS: &[&[&str]] = &[
    &["function* g() {} var GF = Object.getPrototypeOf(g); var result = (GF === Object.getPrototypeOf(function* () {})) + ',' + (Object.getPrototypeOf(GF) === Object.getPrototypeOf(function () {}));"],
    &["function* g() {} var GP = Object.getPrototypeOf(g.prototype); var IP = Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]())); var result = (Object.getPrototypeOf(GP) === IP) + ',' + (Object.getPrototypeOf(g()) === g.prototype);"],
    &["function* g() {} var result = Object.getOwnPropertyNames(g.prototype).length + ',' + g.prototype.hasOwnProperty('constructor');"],
    &["function* g() {} var d = Object.getOwnPropertyDescriptor(g, 'prototype'); var result = '' + d.writable + d.enumerable + d.configurable;"],
    &["function* g() {} var GP = Object.getPrototypeOf(g.prototype); var it = g(); it.ts = Object.prototype.toString; var result = it.ts() + GP[Symbol.toStringTag] + Object.getPrototypeOf(g)[Symbol.toStringTag];"],
    &["function* g() {} var GP = Object.getPrototypeOf(g.prototype); var result = GP.next.length + GP.return.length + GP.throw.length + GP.next.name + GP.return.name + GP.throw.name;"],
    &["function* g() {} var GF = Object.getPrototypeOf(g); var GP = GF.prototype; var result = (GP.constructor === GF) + ',' + (GF.constructor.prototype === GF) + ',' + GF.constructor.name;"],
    &["function* g() {} g.prototype = null; var it = g(); var GP = Object.getPrototypeOf(Object.getPrototypeOf(function* () {}).prototype); var result = Object.getPrototypeOf(it) === Object.getPrototypeOf(function* () {}).prototype;"],
    &["function* g() {} try { new g(); } catch (e) { var result = e.constructor.name; }"],
    &["var o = { *m() {} }; try { new o.m(); } catch (e) { var result = e.constructor.name + o.m.hasOwnProperty('prototype'); }"],
    &["function* g() {} var GP = Object.getPrototypeOf(g.prototype); try { var o = { next: GP.next }; o.next(); } catch (e) { var result = e.constructor.name; }"],
    &["function* g() {} var GP = Object.getPrototypeOf(g.prototype); try { var o = [][Symbol.iterator](); o.r = GP.return; o.r(); } catch (e) { var result = e.constructor.name; }"],
    &["function* g() { yield 1; } var it = g(); var result = it[Symbol.iterator]() === it;"],
    &["function* g() {} var result = g.name + g.length + (function* (a, b) {}).length;"],
];

#[test]
fn basics_match_node() {
    match_node(BASICS);
}

#[test]
fn abrupt_completions_match_node() {
    match_node(ABRUPT);
}

#[test]
fn delegation_matches_node() {
    match_node(DELEGATION);
}

#[test]
fn generator_objects_match_node() {
    match_node(OBJECTS);
}

#[test]
fn generator_function_constructor_fails_cleanly() {
    // CreateDynamicFunction comes with `eval` and `Function` (Phase 2).
    let src = "function* g() {} var GF = Object.getPrototypeOf(g).constructor; GF('yield 1');";
    assert_eq!(run(&mut vm(false), &[src]), "throw:undefined");
}

#[test]
fn deep_and_many_generators_survive_collection() {
    // Many suspended generators, each holding objects, under GC stress.
    let src = "function* g(n) { let o = { n }; let a = [o, o]; while (true) { yield a[1].n; o = { n: o.n + 1 }; a = [o, o]; } } \
               var gs = []; for (var i = 0; i < 50; i++) { gs[i] = g(i); gs[i].next(); } \
               var s = 0; for (var k = 0; k < 3; k++) for (var i = 0; i < 50; i++) s += gs[i].next().value; var result = s;";
    // Each generator gives n+1, n+2, n+3 for n = 0..49.
    let expected: i32 = (0..50).map(|n| 3 * n + 6).sum();
    let want = format!("n:{:016x}", f64::from(expected).to_bits());
    assert_eq!(run(&mut vm(true), &[src]), want);
    // Recursion through generators nests the dispatch loop: deep enough is
    // a RangeError, not a native stack overflow.
    let src = "function* g(n) { yield* g(n + 1); } g(0).next();";
    assert_eq!(run(&mut vm(false), &[src]), "throw:RangeError");
}
