//! `tests/diff/async/job-order.js` (side task): the Promise job order the
//! differential test checks against Node.js, run here on a VM with the heap
//! verifier and poisoning on, then again under GC stress. The order is the
//! spec's, so it must not depend on when the collector runs. `NODE_LOG` is
//! Node 22's output for the file.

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

/// Runs `src`, then its jobs; the global `log` afterwards.
fn run(stress: bool, src: &str) -> String {
    let mut vm = Vm::new(options(stress)).unwrap();
    let f = compile_script_source(src).unwrap_or_else(|e| panic!("{e}"));
    let base = vm.stack_top();
    let out = vm.run_script(&f).expect("loads");
    assert!(matches!(out, Outcome::Returned(_)), "script: {out:?}");
    let out = vm.run_jobs();
    assert!(matches!(out, Outcome::Returned(_)), "jobs: {out:?}");
    assert_eq!(vm.stack_top(), base, "the stack unwinds after the jobs");
    assert_eq!(vm.pending_jobs(), 0);
    let v = vm.global("log").expect("a log");
    String::from_utf16(&vm.string_units(v).expect("a string log")).unwrap()
}

const NODE_LOG: &str = r#"resolve same true
reject wraps true
resolvers 1 1 function []
then read synchronously 1
outer is a different promise true
then on non-promise TypeError
non-callable executor TypeError
lengths 1 2 1 1
catch called then with undefined function
async throw before await returns a promise true
script end
A1
B1
reject reason is the promise true
executor throw TypeError
executor settled first
counted.then called
asyncThenable.then
tick 1
spied spy
withResolvers reject nope
x0
y0
await native promise resumed
rv
early URIError
outer job
sibling job
A2
B2
pass reason why
finally throw wins RangeError
counted C reads 1
throw after resolve ok
tick 2
x1
y1
await thenable resumed
caught TypeError
nested job
A3
B3
pass value kept
asyncThenable late
outer adopted in
tick 3
same error true
x2
y2
rp
finally keeps orig
finally keeps reason origR
finally rejection wins finR
finally waited, keeps slow
finally got 0 arguments
x done
y done
"#;

fn source() -> String {
    format!(
        "var log = ''; function print(s) {{ log += s + '\\n'; }}\n{}",
        include_str!("../../../tests/diff/async/job-order.js")
    )
}

#[test]
fn promise_job_order_matches_node() {
    let log = run(false, &source());
    assert_eq!(log.lines().count(), 57, "{log}");
    assert_eq!(log, NODE_LOG);
}

#[test]
fn promise_job_order_under_gc_stress() {
    assert_eq!(run(true, &source()), NODE_LOG);
}
