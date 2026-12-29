Status: HELD

# side-callback-fuzz: `array_callbacks` fuzz target

## What was built

A libFuzzer target, `fuzz/fuzz_targets/array_callbacks.rs` (registered in
`fuzz/Cargo.toml`, listed in `fuzz/README.md`). It runs
`Array.prototype`'s callback methods (`every`, `filter`, `find`,
`findIndex`, `findLast`, `findLastIndex`, `forEach`, `map`, `reduce`,
`reduceRight`, `some`) through the whole engine and compares every
callback call (value, index, receiver, `this`, accumulator) and the
result with a model that takes the spec's steps one index at a time.

The engine skips holes with `next_present` (D-081), so a sparse array of
length 2^32 − 1 or an array-like of length 2^53 − 1 costs only its present
elements. The model asks HasProperty for each index from two sorted maps
(the receiver and its prototype), so a shortcut that skips or repeats an
index gives a different call sequence. Inputs cover arrays with an
ordinary prototype and array-likes; indices at 0–31, 2^32 − 2, 2^32 − 1,
2^32, near 2^53; explicit `undefined` next to holes; ToLength edge cases
(negative, fractional, NaN, strings, booleans, `null`, absent,
`Infinity`, 2^32, above 2^53); callbacks that set, delete or inherit
elements ahead of and behind the cursor, change the array's `length`
or throw; `reduce`'s initial value absent, a number or an explicit
`undefined`; and a non-callable callback. `map`'s RangeError for an
array-like longer than 2^32 − 1 and `reduce`'s TypeError for nothing to
reduce are checked too.

Check that the target can fail: a planted off-by-one in the model's
`filter` step after index 2^32 − 2 was caught in about 2,300 runs. The
target then ran 60 s (89k runs) clean, and 10 s in the smoke step.

Only `fuzz/` changed: no engine code, no `ferrojs-core`, no decisions.

## Builds on

`origin/main` at 0631f4e (the merged Phase 1 work, D-135). Touches
`fuzz/Cargo.toml` and `fuzz/README.md` like the other held fuzz branches
(side-math-fuzz, side-sort-fuzz, ...): when combining, keep every
`[[bin]]` entry and README row.

## Gate (2026-12-29)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`: pass
- `cargo test --release`: pass, 0 failures
- Test262: 36333 passing, 0 newly passing, 0 regressions (baseline unchanged)
- diff, node vs node: 64 match; ferrojs: 55 match, 0 differ, 4 pending, 5 skipped
- `tools/fuzz.sh smoke`: pass, all 17 targets, no artifacts
- `tools/bench.sh check --write`: pass, 54 benchmarks, none slower than 3%.
  Counts moved by a few instructions (noise); the baseline was left as on
  main because no engine code changed.
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped (no nightly here), allowed: `ferrojs-core` unchanged
- `tools/deny.sh`: advisories, bans, licenses, sources ok

No independent review: AUTOPILOT step 10 doesn't apply (no `ferrojs-core`,
`unsafe`, GC or JIT change).
