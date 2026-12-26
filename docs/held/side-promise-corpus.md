Status: HELD

# Side task: Promise job-order corpus

Branch `hold/side-promise-corpus`, from `main` at 0631f4e (the D-135 merge
of the Phase 1 work). Test-only: no engine code changed, no decision entry
(D-125 to D-139 are all taken; none is needed).

## What was built

- `tests/diff/async/job-order.js`: 57 printed lines on the Promise job
  order, each printed as it happens so a difference shows where the order
  first goes wrong. Covers two chains taking turns; non-callable `then`
  handlers passing values and reasons through; `finally` ignoring its
  return value, a throw or a rejection replacing the result, a returned
  promise delaying it, and calling its handler with no arguments;
  `Promise.resolve` returning the same promise and `Promise.reject`
  wrapping it; executor throws before and after settling; resolver
  functions' `length` and empty `name`; thenables (`then` read once and
  synchronously, called in a job, first resolver call wins, a throw after
  resolving ignored, resolving later from another job); adopting a promise
  taking two extra jobs; error identity down a chain; `then` on a
  non-promise and a non-callable executor (TypeError); `length`s;
  `catch` calling `this.then` by name; `withResolvers` rejecting; await
  interleaving between two async functions, await of a promise against a
  thenable, an async function returning a promise against a value, a throw
  before the first await, an awaited rejection caught; jobs queued from
  inside a job.
  `Promise.try` is left out: the gate's Node 22 lacks it.
- `crates/ferrojs-vm/tests/promise_job_order.rs`: runs that file with the
  heap verifier and poisoning on, then under GC stress, and compares the
  log with Node 22's output, kept in the test.

## Builds on

Tasks 1.14 (Promise and the job queue, D-110 to D-114) and 1.12g (async
functions, D-100), as merged into `main` by D-135. FerroJS matched Node on
the first run; no bug was found.

## Gate (2026-12-26, this branch)

All steps pass: fmt, clippy `-D warnings`, `cargo test --release`
(including the 2 new tests), Test262, differential test against Node (65
files: 56 match, 0 differ, 4 pending as before, 5 skipped; the new file
matches) and Node against Node (65 match), fuzz smoke, bench check (54
benchmarks, none slower than 3%; the rewritten baseline differed only by
measurement noise and was not committed, since no engine code changed),
dispatch, Miri (skipped: `ferrojs-core` unchanged), cargo-deny.
No independent review: the change touches no `ferrojs-core`, `unsafe`,
GC or JIT code (AUTOPILOT.md step 10).

Test262: 36333 passing (0 newly passing, 0 regressions).
