Status: HELD

# Side task: compare strings in place (hold/side-string-compare)

Run of 2026-12-23 19:12 UTC (scheduled autopilot, merge hold). No lane task
was stopped (1.12c is STUCK on John's question; 1.12f and 1.12g wait on
it), so this run took a side task: the follow-up the 1.17 review noted,
"compare strings in place without allocating".

## What was built

- `string::equal_at` / `string::compare_at` (and `equal` / `compare` on
  handles) in `crates/ferrojs-vm/src/string.rs`: code-unit equality and
  order of two string cells, reading flat strings and flattened ropes in
  64-unit chunks into stack buffers. Two Latin-1 strings compare as bytes;
  otherwise units are decoded per chunk. Different lengths answer
  `equal` without reading units. A rope that hasn't been flattened still
  falls back to copying its units (as before), so `===` still never
  allocates on the GC heap.
- Used by the interpreter's `same_string` (`===`, `!==`, `==` between
  strings) and `string_order` (`<`, `>`, `<=`, `>=` between strings,
  IsLessThan step 3), and by `object::same_value` (SameValue). Before,
  each comparison copied both strings into two `Vec<u8>` and two
  `Vec<u16>`.
- Tests: `crates/ferrojs-vm/tests/string_compare.rs` (every length around
  the chunk size, a first difference at every position, prefixes, mixed
  widths, 0xff vs 0x100, code-unit vs code-point order, all nine pairs of
  flat / rope / flattened-rope shapes, GC stress, and a script through the
  interpreter). New Node-checked diff file
  `tests/diff/basics/string-compare.js` (runs on FerroJS today: matches).
- Benchmark: new `strings` group (`crates/ferrojs-bench/benches/strings.rs`,
  registered in its Cargo.toml): 500 rounds of `<`, `===`, `==`, `>=` on
  80-unit strings. Measured against the unchanged engine:
  `equal_latin1` 7,514,723 → 4,271,552 (−43%), `differ_two_byte`
  10,238,972 → 5,411,023 (−47%). Side effect: `scaling/concat_index_n`
  and `_2n` −21% (its `===` on one-unit strings). Every other benchmark
  within ±0.03%.

## Builds on

`main` at the 1.17 ropes merge (D-067) and the CI fix (D-068). Touches only
the bodies of `same_string` / `string_order` in `interp.rs` (lanes 1.13d/e/i
call them but don't edit them), one line of `object.rs`, and adds code to
`string.rs`, which no lane branch changes. The bench baseline gains two
lines and the `concat_index` counts change: whoever combines branches
should re-run `tools/bench.sh check --write` after merging.

## Gate (all steps run on this branch)

- fmt, clippy `-D warnings`: pass
- `cargo test --release`: pass (42 test binaries, 0 failures)
- Test262: 12313 passing (+0, 0 regressions)
- diff `--engine node`: 18/18 match; `--engine ferrojs`: 3 match, 0 differ,
  1 pending, 14 skipped
- fuzz smoke: pass
- bench check `--write`: 29 benchmarks, 0 slower than 3% (two new)
- dispatch-flat: pass (all within 1%)
- Miri: skipped (no nightly here; `ferrojs-core` unchanged)
- cargo-deny: pass

No independent review: not risky, and no `ferrojs-core`, `unsafe`, GC, JIT
or deopt change (AUTOPILOT step 10). No new decision (no D-number used).
