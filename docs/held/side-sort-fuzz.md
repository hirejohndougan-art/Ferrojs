Status: HELD

# Side task: `array_sort` fuzz target (hold/side-sort-fuzz)

## What was built

A new libFuzzer target, `fuzz/fuzz_targets/array_sort.rs`, registered in
`fuzz/Cargo.toml` and described in `fuzz/README.md`. It runs
`Array.prototype.sort` (task 1.13g, D-082) through the whole engine
(`ferrojs::Engine`) and checks what the script prints against a model
written in the target from ECMA-262 §23.1.3.30:

- the receiver is an array or an array-like object, with holes,
  `undefined`, integers, strings (an astral character against U+FFFF,
  digit strings, a NUL) and objects whose `toString` runs script code;
- values inherited from `Array.prototype` / `Object.prototype` count as
  present (HasProperty) and are sorted; after the tail is deleted they
  show through again;
- no comparator: stable order by ToString code units, `undefined` last;
- seven consistent comparators: ascending, descending, a string result,
  an object with `valueOf`, ±Infinity, `-0` for ties, and one that writes
  to the receiver on every call (writes below `len` are overwritten or
  deleted by steps 7-10, writes at `len` or above stay and grow an
  array's `length`). Stability is checked through object identities, and
  the comparator must never see `undefined`;
- a comparator that throws on its n-th call: the sort throws after
  exactly n calls and the receiver is unchanged (nothing is written back
  before step 4 finishes);
- a non-callable comparator: `TypeError`, no calls, receiver unchanged;
- an inconsistent comparator (answers from a table): the result is still
  a permutation of the present values, with the deleted tail.

One input in eight with at least two elements runs under GC stress (a
collection before every allocation), with at most 6 elements.

The input is decoded by hand (a 4-byte header, then 2 bytes per element)
rather than with `arbitrary`'s derive: libFuzzer starts with inputs of a
few bytes, and the derived header (4-byte enum tags, a non-final `Vec`
with a geometric length) kept early inputs to 0-3 elements. Short inputs
read as zeros, so gc-stress is keyed to a non-zero value; otherwise
nearly every early input ran under stress at about 3 inputs a second.

The checks were tested by breaking the model five ways (descending order
reversed, ties reversed, the throw-count off by one, the mutation marker
ignored, text order reversed); a fresh 60-120 s run caught each one.

## Builds on

`main` at 0631f4e: `Array.prototype.sort` from 1.13g, the embedding API
(1.9) and `Options::gc_stress`. Only `fuzz/` and this file change; no
engine code, so no review under AUTOPILOT step 10 and no Miri run needed
(`ferrojs-core` unchanged). No decision entry: none was needed (and
D-125 to D-139 are all used by hold/ branches).

## Findings

None. A 25-minute run (about 25,000 inputs, 1,378 corpus entries) found
no difference from the model and no crash.

## Gate (2026-12-25)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --release`: pass
- Test262: 36,333 passing, 0 newly passing, 0 regressions (baseline
  unchanged)
- `ferrojs-diff --engine node` and `--engine ferrojs`: pass (64 files: 55
  match, 4 pending, 5 skipped)
- `tools/fuzz.sh smoke`: pass, all 17 targets including `array_sort`
  (2,325 inputs in 10 s)
- `tools/bench.sh check --write`: pass, 54 benchmarks, none slower; the
  rewrite moved counts by a few instructions of noise only, so the
  baseline was left as it was
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped by the script (no nightly; `ferrojs-core`
  unchanged against origin/main)
- `tools/deny.sh`: pass
