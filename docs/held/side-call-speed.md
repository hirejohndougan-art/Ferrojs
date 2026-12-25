Status: HELD

# Side task: faster closure calls (hold/side-call-speed, D-137)

Run of 2026-12-24 21:12 Central (scheduled autopilot, merge hold). Every
lane task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD, and every
earlier side branch was HELD or already on `main`, so this run took a
small speed fix for code on `main`: D-135 listed slowdowns left to trace,
`loop_with_calls` among them.

## What was built

- `crates/ferrojs-vm/src/interp.rs`:
  - Callgrind on a loop with one call per iteration showed about 3,500
    instructions per iteration, of which about 430 went on three
    `function_word` reads (each with a heap liveness check) and about 200
    on allocating and freeing the arguments `Vec`.
  - `closure_word` reads a closure's internal word. `call`,
    `call_other` and `call_accessor` read it once and pass it to `enter`,
    which passes it to `write_frame` (split out of `push_frame`; the
    other callers of `push_frame` are unchanged). That removes one of
    the three reads per call.
  - A non-spread call with up to 8 arguments copies them into a stack
    array instead of a `Vec`.
- `conformance/bench-baseline.txt`: the new, lower counts.
- `docs/DECISIONS.md`: D-137.

No new tests: the change keeps behavior the same, and the call paths
(direct, tail, spread, more than 8 arguments, bound functions,
`call`/`apply`, accessors, class-constructor and stack-overflow errors)
are already covered by the unit tests, Test262 and the corpus.

## What it builds on

`main` at 073fc6a (all Phase 1 work, D-135, plus the CI concurrency fix).
Only `ferrojs-vm`'s interpreter changes; `ferrojs-core` doesn't.

## Gate (all passed, on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`
- `cargo test --release`: all pass
- Test262: **36333** passing, 0 newly passing, 0 regressions
- Differential: node vs node 64/64 match; ferrojs 55 match, 0 differ,
  4 pending, 5 skipped (unchanged)
- `tools/fuzz.sh smoke`: no crashes
- `tools/bench.sh check --write`: 54 benchmarks, none slower than 3%;
  `loop_with_calls` -14.3%, `recursion` -15.3%, `unwind` -16.6%,
  `deep_unwind_n` -16.6%, `deep_unwind_2n` -17.1%, `upvalues` -9.5%,
  `closures` -3.8%, `accessors` -2.6%, `arguments` -2.5%
- `tools/dispatch-flat.sh`: flat (all within 1%)
- `tools/miri.sh`: skipped, which the rule allows because `ferrojs-core`
  is unchanged (no nightly here)
- `tools/deny.sh`: advisories, bans, licenses and sources all ok
- Independent review (an Opus 5.5 subagent that hadn't seen the work)
  checked GC rooting, tail calls, which word goes with which callee, and
  error order: nothing serious.

## Merging

This branch conflicts with `hold/side-builtins-bench` only in
`conformance/bench-baseline.txt` and the end of `docs/DECISIONS.md` (list
files: keep both sides, then rerun `tools/bench.sh check --write`).
