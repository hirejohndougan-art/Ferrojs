//! Destructuring and the iterator protocol (task 1.12c, D-126): every
//! case gives Node's result, with the heap verifier on and again under GC
//! stress.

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

/// An iterable that logs what is done to it into `log`: `next` gives
/// 1, 2, 3 and then is done; `return` is logged.
const IT: &str = "var log = ''; function mk(n) { var i = 0; return { [Symbol.iterator]() { log += 'i'; return this; }, \
    next() { log += 'n'; i++; return i > n ? { done: true } : { value: i, done: false }; }, \
    return() { log += 'r'; return {}; } }; }";

const DECLARATIONS: &[&[&str]] = &[
    &[D, "var [a, b = 5, , ...r] = [1, undefined, 3, 4, 5]; var result = a + ',' + b + ',' + d(r);"],
    &["let [a, [b, [c]]] = [1, [2, [3]]]; var result = a + b + c;"],
    &["const [a, b] = [1]; var result = a + ',' + b;"],
    &[D, "let [...r] = []; var result = d(r);"],
    &["var { x, y: { z = 9 } = {}, ...rest } = { x: 1, q: 2, w: 3 }; var result = x + ',' + z + ',' + rest.q + rest.w + rest.x;"],
    &["var k = 'key'; let { [k]: v, ...r } = { key: 1, other: 2 }; var result = v + ',' + r.key + ',' + r.other;"],
    &["let { length } = 'abc'; var result = length;"],
    &["let { 0: a, 1: b } = [7, 8]; var result = a + b;"],
    &["let { f = () => 1, g = function () {}, h = function n() {} } = {}; var result = f.name + ',' + g.name + ',' + h.name;"],
    &["let [f = () => 1] = []; var result = f.name;"],
    &["function f() { let [a, b] = [1, 2]; [a, b] = [b, a]; return a + ',' + b; } var result = f();"],
    &["let {} = null;"],
    &["let {} = undefined;"],
    &["let [] = {};"],
    &["let [a] = 1;"],
    // TDZ: a default reading a later name.
    &["let [a = b, b] = [];"],
    &["let [a, b = a] = [1]; var result = b;"],
    &["function f() { let { a = a } = {}; } f();"],
    // Script-level `let` and `var` patterns are globals.
    &["let [a] = [1]; var { b } = { b: 2 }; var result = a + b + this.b;"],
    &["'use strict'; var [a] = [3]; var result = a;"],
    // Closures capture pattern-bound names.
    &["function f() { let { a } = { a: 1 }; return () => a; } var result = f()();"],
    &["var fs = []; for (let i = 0; i < 3; i++) { let [x] = [i]; fs[i] = () => x; } var result = fs[0]() + fs[1]() + fs[2]();"],
    &["try { throw [1, { m: 2 }]; } catch ([a, { m }]) { var result = a + m; }"],
    &["try { throw null; } catch ({ m }) {}"],
    &["function f() { try { throw {}; } catch ({ m = () => 3 }) { return m(); } } var result = f();"],
];

const ITERATION: &[&[&str]] = &[
    // Exhausted iterators are not closed; unfinished ones are.
    &[IT, "var [a, b] = mk(2); var result = a + b + log;"],
    &[IT, "var [a, b] = mk(1); var result = a + ',' + b + log;"],
    &[IT, "var [a] = mk(3); var result = a + log;"],
    &[IT, "var [] = mk(3); var result = log;"],
    &[IT, "var [, , ] = mk(3); var result = log;"],
    &[IT, "var [...r] = mk(3); var result = r.length + log;"],
    // An elision doesn't read the value.
    &["var log = ''; var it = { [Symbol.iterator]() { return this; }, next() { return { get done() { log += 'd'; return false; }, get value() { log += 'v'; return 1; } }; } }; var [,] = it; var result = log;"],
    // A throw from a default, a setter or a nested pattern closes; a
    // throw from next doesn't.
    &[IT, "try { var [a = (() => { throw 1; })()] = { [Symbol.iterator]() { return { next() { return { done: false }; }, return() { log += 'r'; return {}; } }; } }; } catch (e) { var result = e + log; }"],
    &[IT, "var o = { set p(v) { throw 2; } }; try { [o.p] = mk(3); } catch (e) { var result = e + log; }"],
    &[IT, "try { var [{ x }] = { [Symbol.iterator]() { return { next() { return { value: null, done: false }; }, return() { log += 'r'; return {}; } }; } }; } catch (e) { var result = (e instanceof TypeError) + log; }"],
    &["var log = ''; var it = { [Symbol.iterator]() { return { next() { throw 3; }, return() { log += 'r'; } }; } }; try { var [a] = it; } catch (e) { var result = e + log; }"],
    // `return` errors: a TypeError for a non-object result on a normal
    // completion; ignored on a throw completion.
    &["var it = { [Symbol.iterator]() { return { next() { return { value: 1, done: false }; }, return() { return 1; } }; } }; var [a] = it;"],
    &["var it = { [Symbol.iterator]() { return { next() { return { value: 1, done: false }; }, return() { throw 9; } }; } }; try { var [a = (() => { throw 4; })()] = [undefined]; var [b] = it; } catch (e) { var result = e; }"],
    &["var it = { [Symbol.iterator]() { return { next() { return { value: undefined, done: false }; }, return() { throw 9; } }; } }; try { var [a = (() => { throw 4; })()] = it; } catch (e) { var result = e; }"],
    &["var it = { [Symbol.iterator]() { return 1; } }; var [a] = it;"],
    &["var it = { [Symbol.iterator]: 1 }; var [a] = it;"],
    &["var it = { [Symbol.iterator]() { return { next: 1 }; } }; var [a] = it;"],
    &["var it = { [Symbol.iterator]() { return { next() { return 1; } }; } }; var [a] = it;"],
    // Array iterators.
    &["var i = [1, 2].values(); var a = i.next(); var b = i.next(); var c = i.next(); var result = a.value + b.value + '' + a.done + c.done + c.value + i.next().done;"],
    &[D, "var result = d([...[7, 8].keys()]) + d([...[7, 8].entries()][1]);"],
    &["var result = [][Symbol.iterator] === [].values;"],
    &["var i = [][Symbol.iterator](); var p = Object.getPrototypeOf(i); var q = Object.getPrototypeOf(p); var result = typeof p.next + p[Symbol.toStringTag] + (q[Symbol.iterator]() === q) + (i[Symbol.iterator]() === i) + Object.keys(i).length;"],
    &["var o = { n: [].values().next }; o.n();"],
    &["var o = { length: 2, 0: 'a', 1: 'b' }; o.v = [].values; var i = o.v(); var result = i.next().value + i.next().value + i.next().done;"],
    &["var a = [1, 2, 3]; var s = ''; for (var i = a.values(), r = i.next(); !r.done; r = i.next()) { s += r.value; if (r.value === 1) a[3] = 4; } var result = s;"],
    &["function f() { return [...arguments]; } var result = f(1, 2).length + typeof arguments;"],
];

const ASSIGNMENT: &[&[&str]] = &[
    &["var a, b; var r = [a, b] = [1, 2]; var result = a + b + r.length;"],
    &["var a, b; [a, b] = [b, a] = [7, 8]; var result = a + ',' + b;"],
    &["var o = {}; ({ a: o.k, b: o['m'] = 3 } = { a: 1 }); var result = o.k + o.m;"],
    &["var o = {}; [o.a, ...o.r] = [1, 2, 3]; var result = o.a + o.r.length;"],
    &["var x; ({ x = function () {} } = {}); var result = x.name;"],
    &["var x, y; ({ x, ...y } = { x: 1, y: 2, z: 3 }); var result = x + y.y + y.z + ('x' in y);"],
    // Reference, then step, then default, then store.
    &["var s = ''; var o = { set p(v) { s += 'set' + v; } }; function t() { s += 't'; return o; } var it = { [Symbol.iterator]() { return { next() { s += 'n'; return { value: undefined, done: false }; }, return() { s += 'r'; return {}; } }; } }; [t().p = (s += 'd', 1)] = it; var result = s;"],
    &["var s = ''; function k() { s += 'k'; return 'p'; } function t() { s += 't'; return {}; } ({ [k()]: t().q } = { get p() { s += 'g'; } }); var result = s;"],
    &["'use strict'; const c = 1; [c] = [2];"],
    &["'use strict'; [undeclared] = [1];"],
    &["[undeclared2] = [1]; var result = undeclared2;"],
    &["({} = null);"],
];

const PARAMETERS: &[&[&str]] = &[
    &["function f([u, v], { w }) { return u + v + w; } var result = f([1, 2], { w: 3 }) + ',' + f.length;"],
    &["function f({ a } = { a: 4 }, [b] = [a + 1], ...[c, d]) { return a + ',' + b + ',' + c + ',' + d; } var result = f() + ' ' + f({ a: 1 }, undefined, 7, 8) + ' ' + f.length;"],
    &["function f(x, { y = x }) { var x; return x + y; } var result = f(1, {});"],
    &["function f({ a }) { return () => a; } var result = f({ a: 9 })();"],
    &["function f(a = b, { b }) {} f(undefined, { b: 1 });"],
    &["function f({ a }) { return arguments.length + arguments[0].a; } var result = f({ a: 5 }, 2);"],
    &["function f([a]) {} f();"],
    &["var result = (([a, ...b]) => b.length)([1, 2, 3]);"],
    &["var result = (({ f = () => 1 }) => f.name)({});"],
    &["function f({ a }, b) { b = 2; return a + b; } var result = f({ a: 1 });"],
    &["'use strict'; function f({ a: [b] }) { return b; } var result = f({ a: [6] });"],
];

#[test]
fn declarations_match_node() {
    match_node(DECLARATIONS);
}

#[test]
fn iteration_matches_node() {
    match_node(ITERATION);
}

#[test]
fn assignment_matches_node() {
    match_node(ASSIGNMENT);
}

#[test]
fn parameters_match_node() {
    match_node(PARAMETERS);
}

#[test]
fn a_running_array_iterator_is_a_type_error() {
    // GeneratorValidate (CreateIteratorFromClosure): a getter the
    // iterator's closure runs calls `next` again.
    let src = "var it; var o = { 0: 1, get length() { it.next(); return 1; } }; \
               o.v = [].values; it = o.v(); it.next();";
    assert_eq!(run(&mut vm(false), &[src]), "throw:TypeError");
    let src =
        "var it; var o = { 0: 1, get length() { try { it.next(); } catch (e) { return 1; } } }; \
               o.v = [].values; it = o.v(); var result = it.next().value;";
    assert_eq!(run(&mut vm(true), &[src]), "n:3ff0000000000000");
}

#[test]
fn string_iteration_fails_cleanly_until_string_iterators_exist() {
    // %StringIteratorPrototype% isn't built yet.
    assert_eq!(run(&mut vm(false), &["var [a] = 'x';"]), "throw:undefined");
    // Object patterns take a string's characters from its wrapper.
    assert_eq!(
        run(
            &mut vm(true),
            &["var { ...r } = 'xy'; var result = r[0] + r[1];"]
        ),
        "s:78,79"
    );
}
