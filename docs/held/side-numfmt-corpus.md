Status: HELD

# side-numfmt-corpus: number-formatting sweep, even-tie fix (D-138)

Branch `hold/side-numfmt-corpus`, built on `main` at `0631f4e` ("Record the
merge of the held Phase 1 work (D-135)"). Written 2026-12-25 by a scheduled
run while the merge hold lasts; nothing pushed to `main`.

## What was built

- `tests/diff/numfmt/`: four differential files that sweep
  `toFixed`, `toExponential`, `toPrecision` and `String()` /
  `toString(radix)` over deterministic values (a Park-Miller generator, so
  every product is exact): decimal and exact binary ties, the whole double
  range with subnormals, every digit count up to 100, the fixed/exponential
  switch, integers past 2^53 in every radix, argument coercion, RangeError
  and TypeError cases and their order. About 1,250 printed lines.
- The sweep, run locally at 20 times the size with six seeds, found one
  bug: on an exact tie between two shortest candidates Number::toString
  printed the upper digit (Rust's `{:e}`), where Node prints the even one
  (Note 2 of ECMA-262 §6.1.6.1.20), e.g. `String(52005 / 2**18)` gave
  `0.19838333129882813`, Node `0.19838333129882812`. Fixed in
  `ferrojs_bytecode::number::shortest_digits` (D-138), now shared by
  `to_js_string` (String, JSON, property keys) and `toExponential()`.
  Ties are found with `u128` arithmetic on the double's bits, so the
  common path only gains a length check.
- Unit tests for the tie in `ferrojs-bytecode` and `number_format`;
  `to-string.js` has 300 tie cases.
- `fuzz/fuzz_targets/number_convert.rs` now checks the digits against a
  Note 2 reference built from the exact decimal expansion (its old
  assertion compared with Rust's digits and would have flagged the fix).
  Ran 120 s more on top of the smoke run with the tie as a seed: no crash.
- New benchmark `value/number_text/to_js_string.mixed` (2,284,155
  instructions) for the hot path the fix touches.

## Gate (all on this branch)

- fmt, clippy `-D warnings` (workspace and fuzz crate), `cargo test --release`: pass.
- Test262: **36333** passing, 0 newly passing, 0 regressions (baseline unchanged).
- Differential: node vs node 68/68 match; ferrojs 59 match, 0 differ,
  4 pending (pending.txt, unchanged), 5 skipped.
- Fuzz smoke: 16 targets, no crash. Bench check: 55 benchmarks, none
  slower than 3% (one new; baseline rewritten with `--write`, noise only).
  Dispatch-flat: pass. Miri: skipped, `ferrojs-core` unchanged.
  cargo-deny: advisories, bans, licenses, sources ok.
- No independent review: the change touches no `ferrojs-core`, `unsafe`,
  GC or JIT code (AUTOPILOT step 10).

## Merging

Touches `crates/ferrojs-bytecode/src/number.rs`,
`crates/ferrojs-vm/src/builtins/number_format.rs`, the `number_convert`
fuzz target, `benches/value.rs`, `docs/DECISIONS.md` (D-138 appended) and
`conformance/bench-baseline.txt` (list file: on conflict, re-run
`tools/bench.sh check --write`).

## Also seen

The newest `workflow_dispatch` CI run on `main` (51647338892, at
`0631f4e`) failed only because `platforms (macos-latest)` was cancelled
before any step ran (runner, not code); Windows and every Linux job
passed. It was not re-run from here.
