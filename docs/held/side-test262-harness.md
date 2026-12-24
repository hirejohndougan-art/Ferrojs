Status: HELD

# Side task: end-to-end tests for the Test262 runner (hold/side-test262-harness, D-133)

Run of 2026-12-24 11:12 UTC (scheduled autopilot, merge hold). Every lane
task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD, none stopped, so
this run took a side task. Benchmarks and fuzz targets for main's code
are already covered by other side branches; the Test262 runner, which
the conformance number and the baseline rule rest on, had only unit
tests, and no lane touches it.

## What was built

- `crates/ferrojs-test262/tests/suite.rs` (5 tests): a fake checkout in
  a temp directory (19 test files making 29 runs, plus a `_FIXTURE` file,
  non-`.js` files and 5 files that must be skipped: no metadata,
  unterminated metadata, a missing include, an invalid negative phase,
  `CanBlockIsFalse`) run through `run_suite` with a scripted engine.
  Checks every job id and mode (default/strict, `onlyStrict`, `noStrict`,
  `raw`, `module`, raw module), the unmodified body, every prelude kind
  (strict directive, `doneprintHandle.js` before includes, includes in
  harness subdirectories, no harness for raw), skip counts, `prefixes`,
  `include_intl` (both `intl402/` and `staging/intl402/`), `can_block`
  both ways, verdict reasons, per-area and per-feature counts and the
  terminal summary; a checkout missing `harness/` or `test/` is an error.
- `crates/ferrojs-test262/tests/baseline_gate.rs` (6 tests): the real
  `test262` binary on FerroJS, with the gate's arguments (the same file
  for `--baseline` and `--write-baseline`), on a 4-file suite with stub
  harness files. Checks: a regression exits 1 and leaves the baseline
  byte-for-byte unchanged even when other tests newly pass; a clean run
  adds new passes, keeps unrun entries and is idempotent; a `--filter`ed
  run doesn't see breakage outside the filter and keeps those entries,
  while the full run catches it; a deleted test is not a regression; the
  JSON report (`--out`) and `--show-failures`; usage errors, a missing
  baseline file and a missing suite exit 2.
- Mutation check: making the binary write the baseline despite
  regressions fails 2 tests; making `updated_baseline` drop unrun entries
  fails 3. Both restored.
- `docs/DECISIONS.md`: D-133.
- `conformance/bench-baseline.txt`: rewritten by `tools/bench.sh check
  --write` (no engine code changed; counts moved by at most 0.05%).

No engine code changed; `ferrojs-core` is untouched, so no Miri CI run
and no independent review were required (AUTOPILOT.md step 10).

## What it builds on

main at 073fc6a (after 1.17 ropes and D-068). Independent of every lane
branch; only new files under `crates/ferrojs-test262/tests/`, plus the
D-133 entry and the bench baseline.

## Gate result (on this branch)

- `cargo fmt --all --check`: ok
- `cargo clippy --all-targets -- -D warnings`: ok
- `cargo test --release`: all pass (11 new tests)
- Test262 (suite 2e58f87d): 103,348 runs, **12,313 passed**, 22,865
  failed, 68,170 not run; baseline 12,313 before, 0 newly passing,
  0 regressions
- differential: node vs node 17/17 match; ferrojs 2 match, 0 differ,
  1 pending (basics/arithmetic.js, `Object.is`, 1.13a), 14 skipped
- `tools/fuzz.sh smoke`: ok, no crashes
- `tools/bench.sh check --write`: 27 benchmarks, 0 slower than 3%
- `tools/dispatch-flat.sh`: ok on the second run (all within ±0.03%).
  The first run failed once: `interp/run.global_strings` padded build
  4,566,765 vs 4,518,773 (-1.05%, limit 1%); the rerun gave 4,517,718 ->
  4,518,778 (+0.02%). Nothing in this branch can affect that benchmark
  (test files only), so this looks like a rare non-deterministic count in
  that benchmark; worth watching if it recurs on other branches.
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no nightly here:
  static.rust-lang.org is blocked by the network policy)
- `tools/deny.sh`: advisories, bans, licenses, sources ok
