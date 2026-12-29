Status: HELD

# Side task: `promise_order` fuzz target (promise job order against a spec model)

Branch `hold/side-promise-order-fuzz`, started from `origin/main` at 0631f4e
(the recorded merge of the held Phase 1 work, D-135). Built by a scheduled
autopilot run on 2026-12-29 under John's merge hold; not merged. Every lane
task (1.12b–1.15) was already HELD and none had stopped, so this run took a
side task (prompt step 3b). No decision entry: nothing here is hard to
change, and no engine code changed.

## Why

The script fuzz targets (`run_script`, `gen_script`, and `gen_features` on
its own branch) catch panics, verifier failures and differences between
heap sizes. None of them knows what a program *should* print, so a promise
reaction that runs one tick early or late passes all of them. Job order is
where engines most often get the spec subtly wrong (the extra ticks of
resolving with a promise, of `return`ing one from an async function, of
`finally`, the already-resolved flag of thenables), and Test262 covers only
some combinations.

## What was built

- **`fuzz/fuzz_targets/promise_order.rs`.** A generator of small programs
  made of `Promise.withResolvers` deferreds, `then`/`catch`/`finally` (with
  and without handlers), `Promise.resolve`/`reject`, and async functions
  that print, `await` values, settle deferreds and return or throw,
  optionally inside `try`/`catch`. Values are small numbers, `undefined`,
  promise variables (possibly not assigned yet) and thenable literals whose
  `then` resolves, rejects, throws, does nothing, or resolves and then
  rejects or throws. Self-resolution and settling a not-yet-assigned
  deferred are generated on purpose (both are `TypeError`s).
  An executable model of the ECMA-262 job queue (§27.2 promise abstract
  operations and jobs, `then`, `finally`'s thenFinally/catchFinally with
  PromiseResolve, §27.7 Await and the async return) computes the exact
  output; the target fails if FerroJS prints anything else, ends with an
  uncaught error, or produces bytecode its verifier rejects.
  `PROMISE_ORDER_DUMP=1` prints each program and both outputs;
  `PROMISE_ORDER_DIR=<dir>` writes programs and expected outputs.
- **`tools/promise-order-check.sh [programs]`.** Checks the model itself
  against Node.js: runs the target on uniformly random inputs, writing every
  program and the model's output, then runs each program on Node and fails
  on any difference. Run it after changing the generator or the model.
- `fuzz/Cargo.toml`: the new `[[bin]]`, so `tools/fuzz.sh smoke` runs it.

## What it builds on

`main` at 0631f4e: promises and the job queue (1.14), async functions
(1.12g), `Promise.withResolvers`, the embedding API and its interrupt
handle. Only `fuzz/` and `tools/` change. No other branch touches these
files (other side branches add their own `[[bin]]` blocks to
`fuzz/Cargo.toml`, an append-only conflict).

## Results

- Model vs Node.js v22: 20,001 random programs, 0 differences
  (`tools/promise-order-check.sh 20000`). About 60% of programs have async
  functions, 75% thenables, 40% `finally`, 5% self-resolution TypeErrors.
- FerroJS vs model: 0 differences on those 20,001 programs and on a
  5-minute coverage-guided run (`tools/fuzz.sh run promise_order 300`:
  92,523 programs, 1,481 new coverage units). FerroJS's job ordering
  matches the spec on everything this generator makes; no bug found.

## Gate (2026-12-29, on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`: pass
- `cargo test --release`: pass (448 tests, 0 failed)
- Test262: **36333 passing**, 0 newly passing, 0 regressions
- jsdiff: node vs node 64/64 match; ferrojs 55 match, 0 differ, 4 pending,
  5 skipped
- `tools/fuzz.sh smoke`: pass (17 targets, including `promise_order`)
- `tools/bench.sh check --write`: 54 benchmarks, 0 slower than 3% (the
  rewritten baseline differed only by run-to-run noise of a few
  instructions with no engine change, so it was not committed)
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged
- `tools/deny.sh`: advisories, bans, licenses, sources ok
- Independent review: not required (no `ferrojs-core`, `unsafe`, GC or JIT
  code; AUTOPILOT.md step 10). The model's correctness is checked against
  Node instead.

## Not covered yet (add when they land)

`Promise.all`/`race`/`allSettled`/`any` (not on `main`), `queueMicrotask`,
async generators and `for await`, subclassed promises (species), and a
patched `Promise.prototype.then` (observable `then` lookups).
