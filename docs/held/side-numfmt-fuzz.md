Status: HELD

# Side task: a fuzz target for Number formatting (`hold/side-numfmt-fuzz`)

Run of 2026-12-26 23:12 UTC (scheduled autopilot, merge hold). Every lane
task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD and none had
stopped, so this run took a side task (step 3b). Not merged: John's hold.

## What was built
- `fuzz/fuzz_targets/number_format.rs`, a new libFuzzer target (and its
  `[[bin]]` entry and README row). It calls `Number.prototype.toFixed`,
  `toExponential`, `toPrecision` and `toString(radix)` from scripts — on
  primitives, on Number objects, through `call`, and on a string `this` —
  with numbers from an edge table (signed zeros, NaN, the infinities,
  ties such as 2.5 and 1.005, 10^21 and its neighbours, 1e23, the
  subnormal limits), small integers, decimals and raw bits, and arguments
  from -2 to 102, with fractions, `undefined`, none, NaN and ±Infinity.
- The model is written from the spec text (§21.1.3.3–.6, §6.1.6.1.20)
  on the exact value `m × 2^e` with a small big-integer type in the
  target, so it shares nothing with `number_format.rs` (which relies on
  Rust's float formatter). It checks the exact result string, and the
  error and its order: thisNumberValue's TypeError first, `toFixed`'s
  range check before a non-finite `x`, `toExponential`/`toPrecision`
  returning Number::toString for NaN/±Infinity before their range check,
  `toPrecision(undefined)` as ToString.
- `toString(radix ≠ 10)` is implementation-defined, so it is checked by
  property: digits of the radix, sign, exact integers below 2^53, no
  fraction from 2^53 up, and a value within 2^-40 relative or 16 ulp of
  `x`. Exact round-tripping is not demanded: V8's digits (which FerroJS
  matches) are not exact either — `(1e-7).toString(13)` is 1.6 ulp off
  and `(4.778309726805743e-299).toString(5)` 9.7 ulp, both checked
  against Node 22 in this run.

No engine code changed; no decision entry (D-125–D-139 are all taken by
other hold/ branches, and none was needed).

## What it found
Two model mistakes during development (fixed in the model, not the
engine: e must be floor(log10 x) exactly before rounding, e.g.
`(1e-7).toExponential(16)` = `9.9999999999999995e-8`), then nothing:
about 2.1 million executions in a 15-minute run without a failure.
FerroJS's `toFixed`/`toExponential`/`toPrecision` agree with the exact
model on every input tried.

## Builds on
`origin/main` at 0631f4e (the Phase 1 merge, D-135), task 1.13d's
`number_format.rs` (D-075), and the script-driven fuzz pattern of
`hold/side-math-fuzz`.

## Gate (on this branch, 2026-12-26)
- `cargo fmt --all --check`, `cargo clippy --all-targets -D warnings`: pass
- `cargo test --release`: pass (64 test binaries)
- Test262: 36333 passing, 0 newly passing, 0 regressions
- Differential: node vs node 64/64 match; FerroJS 55 match, 0 differ,
  4 pending, 5 skipped
- `tools/fuzz.sh smoke`: pass, all 17 targets including `number_format`
- `tools/bench.sh check --write`: 54 benchmarks, none slower than 3%
  (the rewritten baseline differed only by noise of a few instructions,
  so it was not committed: no engine code changed)
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no nightly here)
- `tools/deny.sh`: advisories, bans, licenses, sources ok
- Independent review: not required (fuzz crate only; no `ferrojs-core`,
  `unsafe`, GC or JIT change)
