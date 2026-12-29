Status: HELD

# side-class-bench: a classes benchmark, and the interp workloads checked against Node.js

Side task (autopilot step 3b), branch `hold/side-class-bench`, started from
`origin/main` at 2026-12-24 (after the Phase 1 merge, D-135). Not merged:
John's merge hold. Run of 2026-12-25 13:12 UTC.

## What was built
- A new instruction-count benchmark `interp/interp/run.classes`: 1,000
  `new` expressions on a derived class (a `super()` call into the base
  constructor, a public field initialiser in each class) plus a method
  call that reaches the base method through `super.m()`. Task 1.12e
  (classes) landed without a benchmark; every other Phase 1 language
  feature on a hot path has one.
- The ten interpreter workloads of `benches/interp.rs` now live in
  `ferrojs_bench::interp` (new `crates/ferrojs-bench/src/interp.rs`),
  following the `control` module pattern of D-132. Its unit test runs every
  workload and checks the result against the value Node.js 22 gives for the
  same source (for the `global_strings` script: globals `n` = 59700 and
  `s.length` = 200). Before this, a workload that threw early would have
  been measured anyway and the benchmark would time the wrong thing.
- The benchmark sources are byte-for-byte unchanged, so the existing nine
  counts did not move (all within ±0.01%, Valgrind noise).

## Builds on
- 1.7b/1.7c/1.7e/1.8e/1.12b–1.12g benchmarks (D-047, D-050, D-053, D-095),
  1.12e classes, and the workload-check pattern of D-132. No new decision.

## Gate (2026-12-25, this branch)
- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --release`: pass.
- Test262: 36333 passing of 103348 runs, 0 regressions, 0 newly passing
  (baseline unchanged).
- Differential: node vs node 64/64 match; ferrojs 55 match, 0 differ,
  4 pending, 5 skipped.
- `tools/fuzz.sh smoke`: 16 targets, no crash.
- `tools/bench.sh check --write`: 55 benchmarks, 0 slower than 3%; new
  `run.classes` = 48,307,090 instructions, written to the baseline.
- `tools/dispatch-flat.sh`: all ten interp benchmarks within 1%
  (classes −0.05%).
- `tools/miri.sh`: ferrojs-core unchanged (no nightly here); no `unsafe`
  or core change, so no independent review was required (step 10).
- `tools/deny.sh`: advisories, bans, licenses, sources ok.

## A lead for a later speed task
`run.classes` costs about 48,000 instructions per iteration (one `new` on
a two-level class with two field initialisers, plus two method calls),
against about 3,300 for a plain call (`loop_with_calls`) and 19,000 for
`properties`. Construction (field definition, `super()` through
`[[Construct]]`, home-object lookup for `super.m`) is the likely place to
look first.
