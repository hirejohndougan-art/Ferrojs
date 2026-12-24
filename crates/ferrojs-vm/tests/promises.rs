//! Promises and the job queue (task 1.14): scripts run, then their jobs,
//! on a VM with the heap verifier on and again under GC stress. The
//! expected logs come from Node.js (the job order is the spec's), except
//! the nesting-depth case, where Node runs out of stack first.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use ferrojs_compiler::compile_script_source;
use ferrojs_core::gc::CxOptions;
use ferrojs_core::heap::HeapOptions;
use ferrojs_vm::host::{DeterministicHost, Host, JobId};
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
    (
        "var log = ''; var p = new Promise(function (res) { log += 'x'; res(1); }); p.then(function (v) { log += 'a' + v; return v + 1; }).then(function (v) { log += 'b' + v; throw new TypeError('t'); }).catch(function (e) { log += 'c' + e.name; }).finally(function () { log += 'f'; }); log += 's';",
        "xsa1b2cTypeErrorf",
    ),
    (
        "var log = ''; var t = { then: function (r) { log += 'T'; r(1); } }; Promise.resolve(t).then(function () { log += 'A'; }); var p = Promise.resolve(); p.then(function () { log += 'B'; }).then(function () { log += 'C'; }).then(function () { log += 'D'; });",
        "TBACD",
    ),
    (
        "var log = ''; var r; var p = new Promise(function (x) { r = x; }); r(p); p.then(null, function (e) { log += e.name + (e instanceof TypeError); });",
        "TypeErrortrue",
    ),
    (
        "var log = ''; var thrower = { get then() { throw new RangeError('g'); } }; Promise.resolve(thrower).catch(function (e) { log += e.name; });",
        "RangeError",
    ),
    (
        "var log = ''; new Promise(function () { throw new SyntaxError('e'); }).catch(function (e) { log += e.name; }); new Promise(function (r) { r('ok'); throw new Error('late'); }).then(function (v) { log += v; });",
        "SyntaxErrorok",
    ),
    (
        "var log = ''; try { Promise(function () {}); } catch (e) { log += e.name; } try { new Promise(1); } catch (e) { log += e.name; }",
        "TypeErrorTypeError",
    ),
    (
        "var log = ''; function C(ex) { ex(function (v) { log += 'res' + typeof v; }, function (r) { log += 'rej' + r; }); } C.resolve = Promise.resolve; C.reject = Promise.reject; C.resolve(3); C.reject(4); log += (C.resolve(Promise.resolve(1)) instanceof C);",
        "resnumberrej4true",
    ),
    (
        "var log = ''; var f = function () {}; function C(ex) { ex(f, f); try { ex(f, f); } catch (e) { log += e.name; } } C.resolve = Promise.resolve; C.resolve(1); function D(ex) { ex(1, 2); } D.resolve = Promise.resolve; try { D.resolve(1); } catch (e) { log += e.name; }",
        "TypeErrorTypeError",
    ),
    (
        "var log = ''; Promise.resolve(1).finally(function () { return 2; }).then(function (v) { log += 'v' + v; }); Promise.reject(1).finally(function () {}).catch(function (r) { log += 'r' + r; }); Promise.resolve(1).finally(function () { throw 9; }).catch(function (r) { log += 't' + r; }); Promise.resolve(5).finally(7).then(function (v) { log += 'n' + v; });",
        "t9n5v1r1",
    ),
    (
        "var log = ''; var p = Promise.resolve(1); p.constructor = undefined; p.then(function (v) { log += 'u' + v; }); var q = Promise.resolve(2); q.constructor = 5; try { q.then(); } catch (e) { log += e.name; } var w = Promise.resolve(3); w.constructor = {}; log += (w.then() instanceof Promise);",
        "TypeErrortrueu1",
    ),
    (
        "var log = ''; var depth = 0; function f() { depth++; return new Promise(function () { f(); }); } f(); log += (depth > 10) + ',' + (depth < 1000);",
        "true,true",
    ),
    (
        "var log = ''; var o = Promise.withResolvers(); log += typeof o.promise + typeof o.resolve + typeof o.reject; o.promise.then(function (v) { log += v; }); o.resolve('R'); o.resolve('S'); o.reject('T');",
        "objectfunctionfunctionR",
    ),
    (
        "var log = ''; var o = { then: Promise.prototype.then }; try { o.then(); } catch (e) { log += e.name; } var t = { then: function (a, b) { log += typeof a + typeof b; }, c: Promise.prototype.catch }; t.c(1);",
        "TypeErrorundefinednumber",
    ),
    (
        "var log = ''; var p1 = Promise.resolve(); var p2 = p1.then(function () { log += '1'; return Promise.resolve('x'); }); p2.then(function (v) { log += v; }); p1.then(function () { log += '2'; }).then(function () { log += '3'; }).then(function () { log += '4'; }).then(function () { log += '5'; });",
        "1234x5",
    ),
    (
        "var log = ''; var p = Promise.reject(new Error('a')); p.then(function () { log += 'no'; }).then(null, function (e) { log += 'pass:' + e.message; }); log += typeof Promise.prototype.then + Promise.prototype.constructor.name + Promise.resolve.length + Promise.prototype.catch.length;",
        "functionPromise11pass:a",
    ),
    (
        "var log = ''; var r; var p = new Promise(function (a, b) { r = a; log += a.length + '' + b.length + (a.name === '') + typeof a.prototype; }); r({ then: 5 }); p.then(function (v) { log += typeof v.then; });",
        "11trueundefinednumber",
    ),
];

#[test]
fn promise_scripts_match_node() {
    for stress in [false, true] {
        for (src, want) in CASES {
            let mut vm =
                Vm::with_host(options(stress), Box::new(DeterministicHost::default())).unwrap();
            assert_eq!(&run(&mut vm, src), want, "{src} (gc stress: {stress})");
        }
    }
}

/// A host that runs the newest job first and records every id it sees.
struct Lifo(Rc<RefCell<Vec<u64>>>, VecDeque<JobId>);

impl Host for Lifo {
    fn random(&mut self) -> f64 {
        0.5
    }
    fn now(&mut self) -> f64 {
        0.0
    }
    fn monotonic_now(&mut self) -> f64 {
        0.0
    }
    fn enqueue_job(&mut self, job: JobId) {
        self.0.borrow_mut().push(job.0);
        self.1.push_back(job);
    }
    fn next_job(&mut self) -> Option<JobId> {
        self.1.pop_back()
    }
}

#[test]
fn the_host_orders_jobs() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let host = Lifo(seen.clone(), VecDeque::new());
    let mut vm = Vm::with_host(options(false), Box::new(host)).unwrap();
    let src = "var log = ''; Promise.resolve().then(function () { log += 'a'; }); \
               Promise.resolve().then(function () { log += 'b'; });";
    assert_eq!(run(&mut vm, src), "ba");
    // Two reaction jobs, each queued once, with different ids.
    let seen = seen.borrow();
    assert_eq!(seen.len(), 2);
    assert_ne!(seen[0], seen[1]);
}

#[test]
fn jobs_wait_for_run_jobs() {
    let mut vm = Vm::new(options(false)).unwrap();
    let f = compile_script_source(
        "var log = 'sync'; Promise.resolve().then(function () { log += ' job'; });",
    )
    .unwrap();
    assert!(matches!(vm.run_script(&f).unwrap(), Outcome::Returned(_)));
    assert_eq!(vm.pending_jobs(), 1);
    let v = vm.global("log").unwrap();
    assert_eq!(
        String::from_utf16(&vm.string_units(v).unwrap()).unwrap(),
        "sync"
    );
    assert!(matches!(vm.run_jobs(), Outcome::Returned(_)));
    let v = vm.global("log").unwrap();
    assert_eq!(
        String::from_utf16(&vm.string_units(v).unwrap()).unwrap(),
        "sync job"
    );
    // An empty queue: nothing to do.
    assert!(matches!(vm.run_jobs(), Outcome::Returned(_)));
}

#[test]
fn an_endless_job_chain_can_be_interrupted() {
    let mut vm = Vm::new(options(false)).unwrap();
    let f = compile_script_source(
        "function again() { return Promise.resolve().then(again); } again();",
    )
    .unwrap();
    assert!(matches!(vm.run_script(&f).unwrap(), Outcome::Returned(_)));
    let flag = vm.interrupt.clone();
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(50));
        flag.store(true, Ordering::Relaxed);
    });
    assert!(matches!(vm.run_jobs(), Outcome::Terminated));
    stopper.join().unwrap();
}

#[test]
fn built_ins_calling_built_ins_hit_the_depth_limit() {
    // `catch` and `finally` call `then`, which here is the method
    // itself: recursion through built-ins alone ends in a RangeError
    // (review of 1.14), not a native stack overflow.
    for stress in [false, true] {
        let mut vm = Vm::new(options(stress)).unwrap();
        let src = "var log = ''; \
            var o = {}; o.then = Promise.prototype.catch; \
            try { o.then(); } catch (e) { log += e.name; } \
            var p = Promise.resolve(); p.then = Promise.prototype.finally; \
            try { p.finally(); } catch (e) { log += ' ' + e.name; }";
        assert_eq!(run(&mut vm, src), "RangeError RangeError");
    }
}

#[test]
fn executors_and_handlers_can_throw_anything() {
    // Primitives and objects thrown from script code called by built-ins
    // come back as the rejection reason, unchanged.
    let mut vm = Vm::new(options(true)).unwrap();
    let src = "var log = ''; \
        new Promise(function () { throw 'str'; }).catch(function (e) { log += e; }); \
        Promise.resolve().then(function () { throw 1.5; }).catch(function (e) { log += e; }); \
        var o = {}; Promise.reject(o).catch(function (e) { log += (e === o); });";
    assert_eq!(run(&mut vm, src), "strtrue1.5");
}
