Status: HELD

# Side task: integer fast path for Number::toString (`hold/side-int-tostring`)

Run of 2026-12-25 17:12 UTC (scheduled autopilot, merge hold). Every lane
task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD and none had
stopped, so this run took a side task: a small speed fix for code on
`main`. D-131 and D-135 list `many_props` (+6.9%) among the slowdowns no
run had traced yet.

## What was built

- Callgrind on the `many_props` workload (`o['k' + i] = i`, 20,000
  times) put 13% of all instructions in `number::to_js_string`: about
  2,250 per small integer, spent on `format!("{x:e}")`, Grisu and
  rebuilding the digit string.
- `crates/ferrojs-bytecode/src/number.rs`: `to_js_string` now prints
  integers of magnitude below 2^53 directly as `i64` decimal digits.
  Every integer in that range is a Number, so the shortest round-trip
  digits are exactly its decimal digits and the spec's plain-integer
  layout applies (k <= n <= 16 < 21). `-0` still prints "0". Everything
  else goes to the unchanged general algorithm (`to_js_string_general`).
- New unit test `integer_fast_path_agrees_with_the_general_algorithm`:
  powers of ten and two with their neighbours, 2^53 - 1 and its
  negation, int32/uint32 edges and 10,000 pseudo-random integers across
  every magnitude, each checked against the general algorithm; plus the
  layouts just past 2^53 (2^53, 2^53 + 2, ±2^60).
- New corpus file `tests/diff/basics/integer-strings.js` (matches Node):
  integer strings around 2^53, powers of ten and two, `String`, `+ ''`,
  templates, `JSON.stringify`, `join`, number-built property keys and
  array indices read back as strings.

No decision entry: the change keeps behaviour identical and is easy to
undo (and D-125 to D-139 are all used by hold/ branches).

## What it builds on

`origin/main` at 0631f4e (the merged Phase 1 work, D-135). Touches only
`ferrojs-bytecode/src/number.rs`, a new corpus file and the bench
baseline; no lane or side branch edits `to_js_string`.

## Gate (all on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`:
  pass. `cargo test --release`: 449 passed, 0 failed.
- Test262: **36,333 passing**, 0 newly passing, 0 regressions (baseline
  unchanged).
- `jsdiff --engine node`: 65 of 65 match. `jsdiff --engine ferrojs`:
  65 files, 56 match, 0 differ, 4 pending, 5 skipped (unchanged apart
  from the new file, which matches).
- `tools/fuzz.sh smoke`: pass (16 targets).
- `tools/bench.sh check --write`: 54 benchmarks, none slower;
  `many_props_n` 15,285,629 -> 13,332,388 (-12.8%), `many_props_2n`
  -13.0%, `push_pop_n` -8.9%, `push_pop_2n` -9.0%; baseline updated.
- `tools/dispatch-flat.sh`: flat. `tools/deny.sh`: advisories, bans,
  licenses, sources ok.
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no CI Miri run
  needed).
- No independent review: no `ferrojs-core`, `unsafe`, GC or JIT change
  and the task is not marked risky (AUTOPILOT.md step 10).

## Left for later

`many_props` still spends most of its time in keyed `put` (dictionary
add and atomizing each new key) and string concatenation;
`global_strings` and `properties` (D-135) are still untraced.
