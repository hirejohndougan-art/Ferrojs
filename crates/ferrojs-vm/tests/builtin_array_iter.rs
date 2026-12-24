//! `Array.prototype`'s callback methods and `sort` (task 1.13g, D-081,
//! D-082): every case gives Node's result, with the heap verifier on and
//! again under GC stress.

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
fn callback_methods_match_node() {
    match_node(&[
        &["var s = []; [3, 1, 2].forEach(function (x, i, o) { s.push(x + ':' + i + ':' + (o.length)); }); \
           var result = s.join();"],
        &["var result = [1, 2, 3].map(function (x) { return { v: x * 2 }; }).map(function (o) { return o.v; }).join();"],
        &["var result = [1, 2, 3, 4, 5].filter(function (x) { return x % 2; }).join() + [].filter(function () {}).length;"],
        &["var result = [1, 2, 3].reduce(function (a, b) { return a + b; }) + ',' + [1, 2, 3].reduce(function (a, b) { return a + b; }, 10);"],
        &["var result = [1, 2, 3].reduceRight(function (a, b) { return a + '<' + b; });"],
        &["var result = [1, 2, 3].some(function (x) { return x > 2; }) + ',' + [1, 2, 3].every(function (x) { return x > 0; }) + \
           ',' + [].some(function () { return true; }) + ',' + [].every(function () { return false; });"],
        &["var a = [5, 6, 7]; var result = [a.find(function (x) { return x > 5; }), a.findIndex(function (x) { return x > 9; }), \
           a.findLast(function (x) { return x < 7; }), a.findLastIndex(function (x) { return x < 7; }), a.find(function () {})].join();"],
        // thisArg, and callbacks reached through call, apply and bind.
        &["var o = { k: 3 }; var result = [1, 2].map(function (x) { 'use strict'; return x * this.k; }, o).join();"],
        &["var FP = Object.getPrototypeOf(function () {}); \
           var result = [1, 2, 3].map(FP.call, function (v) { 'use strict'; return this * 10 + v; }).join();"],
        &["var gt = function (p, x) { return x > p; }.bind(null, 1); var result = [0, 1, 2, 3].filter(gt).join();"],
        // A callback reachable only through an `apply` list or a bound
        // function it drops stays alive (review of 1.13g).
        &["var arr = [1, 2, 3]; var list = [function (x) { list[0] = null; for (var j = 0; j < 50; j++) ({ a: [j] }); return { v: x * 2 }; }]; \
           var r = arr.map.apply(arr, list); var result = r.map(function (o) { return o.v; }).join();"],
        &["var arr = [1, 2, 3]; var cbs = { f: function (x) { cbs.f = null; for (var j = 0; j < 50; j++) ({ a: [j] }); return { v: x }; } }; \
           var b = cbs.f.bind(null); cbs = null; var r = arr.map(b); var result = r.map(function (o) { return o.v; }).join();"],
        // A built-in reached through a bound `apply`, whose arguments
        // live only in the bound function's list, keeps them alive while
        // it runs script code that drops that function (review round 2).
        &["var holder = {}; function setup() { var FP = Object.getPrototypeOf(function () {}); \
           var o = { toString: function () { delete holder.x; for (var j = 0; j < 300; j++) ({ a: [j] }); return 'q'; } }; \
           Object.defineProperty(holder, 'x', { get: FP.apply.bind(Error, null, [o, { cause: { v: 3 } }]), configurable: true }); } \
           setup(); function use() { return holder.x; } var e = use(); var result = e.message + e.cause.v;"],
        // Wrong callbacks and empty reductions.
        &["var result; try { [1].map(null); } catch (e) { result = e.name; }"],
        &["var result; try { [].reduce(function () {}); } catch (e) { result = e.name; }"],
        &["var result; try { [, ,].reduceRight(function () {}); } catch (e) { result = e.name; }"],
        &["var n = 0; var result; try { [1, 2].forEach(function () { n++; throw new RangeError('x'); }); } catch (e) { result = e.name + n; }"],
    ]);
}

#[test]
fn holes_and_changes_during_iteration_match_node() {
    match_node(&[
        // Holes are skipped, except by the find family.
        &["var n = 0; [1, , 3, , ].forEach(function () { n++; }); var m = 0; [1, , 3].find(function () { m++; }); \
           var result = n + ',' + m + ',' + [1, , 3].map(function (x) { return x; }).length + (1 in [1, , 3].map(function (x) { return x; }));"],
        // Elements added past the start length aren't visited; deleted
        // ones aren't either; changed ones are seen as they are then.
        &["var a = [1, 2, 3, 4]; var v = []; a.forEach(function (x, i) { v.push(x); if (i === 0) { a.push(9); delete a[2]; a[3] = 'c'; } }); \
           var result = v.join() + ':' + a.length;"],
        // An inherited element fills a hole.
        &["Array.prototype[1] = 'P'; var v = []; [0, , 2].forEach(function (x) { v.push(x); }); delete Array.prototype[1]; var result = v.join();"],
        // A callback adding an element ahead of the loop is seen.
        &["var s = []; s[1000000] = 'end'; var v = []; s[0] = 'a'; s.forEach(function (x, i) { v.push(x); if (i === 0) s[500] = 'mid'; }); \
           var result = v.join();"],
        // Array-likes and species.
        &["var o = { length: 3, 0: 'a', 2: 'c' }; var m = Array.prototype.map.call(o, function (x) { return x + x; }); \
           var result = Array.isArray(m) + ',' + m.length + ',' + m.join('|');"],
        &["function C(n) { this.made = n; } var a = [1, 2, 3]; a.constructor = C; \
           var r = a.map(function (x) { return x; }); var result = (r instanceof C) + ',' + r.made + ',' + r[2];"],
        // The accumulator stays alive across many calls.
        &["var r = []; for (var i = 0; i < 300; i++) r.push(i); \
           var result = r.reduce(function (acc, x) { return { s: acc.s + x, pad: [x, x] }; }, { s: 0 }).s;"],
    ]);
}

#[test]
fn sort_matches_node() {
    match_node(&[
        &["var result = [3, 20, 100, 1, undefined, , 'b', 'a'].sort().join('|');"],
        &["var a = [3, , undefined, 1]; a.sort(); var result = a.length + ',' + a[0] + a[1] + a[2] + (3 in a);"],
        &["var result = [3, 20, 100, 1, -5].sort(function (a, b) { return a - b; }).join();"],
        &["var result = [3, 1, 2].sort(function () { return NaN; }).join();"],
        // Stable.
        &["var s = []; for (var i = 0; i < 200; i++) s.push({ k: i % 3, i: i }); \
           s.sort(function (a, b) { return a.k - b.k; }); var ok = true; \
           for (var i = 1; i < 200; i++) if (s[i - 1].k === s[i].k && s[i - 1].i > s[i].i) ok = false; var result = ok;"],
        // Larger arrays and comparators returning objects.
        &["var b = []; for (var i = 0; i < 400; i++) b.push((i * 7919) % 400); \
           b.sort(function (x, y) { return { valueOf: function () { return x - y; } }; }); var ok = true; \
           for (var i = 0; i < 400; i++) if (b[i] !== i) ok = false; var result = ok;"],
        // Objects sort by their toString.
        &["var mk = function (s) { return { toString: function () { return s; } }; }; \
           var result = [mk('b'), mk('a'), mk('c')].sort().join();"],
        // Array-likes: holes and undefined go last, extra indices go.
        &["var x = { length: 6, 0: 3, 1: 1, 4: 2, 5: undefined }; Array.prototype.sort.call(x); \
           var result = [x[0], x[1], x[2], x[3], 4 in x, 5 in x].join();"],
        &["var result; try { [2, 1].sort(function () { throw new RangeError('x'); }); } catch (e) { result = e.name; }"],
        &["var result; try { [2, 1].sort(1); } catch (e) { result = e.name; }"],
        &["var result; try { [].sort({}); } catch (e) { result = e.name; }"],
        &["var a = [2, 1]; var result = (a.sort() === a) + a.join();"],
        // The comparator changing the array doesn't break the sort.
        &["var a = [5, 4, 3, 2, 1]; a.sort(function (x, y) { a.length = 0; return x - y; }); var result = a.join();"],
        // A frozen array refuses.
        &["var a = Object.freeze([2, 1]); var result; try { a.sort(); } catch (e) { result = e.name + a.join(); }"],
    ]);
}

/// Cases Node takes too long for (it steps through every index): the
/// expected results are what the spec gives.
#[test]
fn huge_sparse_lengths_take_no_step_per_index() {
    let cases: [(&[&str], &str); 3] = [
        (
            &["var s = []; s[4294967294] = 'z'; s[5] = 'y'; var v = []; s.forEach(function (x, i) { v.push(i + x); }); \
               var result = v.join() + s.reduceRight(function (a, x) { return a + x; }, '') + \
               s.filter(function () { return true; }).length + s.map(function (x) { return x; }).length;"],
            "5y,4294967294zzy24294967295",
        ),
        (
            &["var o = { length: 9007199254740991, 1: 'y', 9007199254740990: 'z', 4294967296: 'w' }; var v = []; \
               Array.prototype.forEach.call(o, function (x, i) { v.push(i + x); }); \
               var result = v.join() + Array.prototype.reduceRight.call(o, function (a, x) { return a + x; }, '');"],
            "1y,4294967296w,9007199254740990zzwy",
        ),
        (
            &["var x = { length: 4294967300, 4294967298: 'b', 7: 'a' }; Array.prototype.sort.call(x); \
               var result = x[0] + x[1] + (7 in x) + (4294967298 in x) + x.length;"],
            "abfalsefalse4294967300",
        ),
    ];
    for stress in [false, true] {
        for (case, want) in &cases {
            let got = run(&mut vm(stress), case);
            let want: Vec<String> = want.encode_utf16().map(|u| format!("{u:x}")).collect();
            assert_eq!(
                got,
                format!("s:{}", want.join(",")),
                "{case:?} (gc stress: {stress})"
            );
        }
    }
}
