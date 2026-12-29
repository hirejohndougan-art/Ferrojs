Status: HELD

# side-bench-baseline: the benchmarks main's baseline was missing

**Branch:** `hold/side-bench-baseline`, from `main` at 0ee91f9 (the D-140
merge). Run of 2026-12-29 19:12 UTC.

## What was built

`conformance/bench-baseline.txt` now lists all 92 benchmarks on `main`,
up from 57. The D-140 merge kept main's old baseline because that
session's toolchain (rustc 1.97) couldn't write counts comparable with
it, and said "the next run with the baseline's toolchain adds the new
benchmarks". This run has that toolchain (rustc 1.100.1 / valgrind-3.22.0),
so it did: `tools/bench.sh check --write`.

Until this lands, the gate does not check these 35 benchmarks for
slowdowns or disappearance:

- the whole `builtins` group (D-136): JSON parse/stringify pairs, sorts,
  string methods, `Object`/`Reflect`, Math, number formatting;
- `interp run.classes`;
- the new `scaling` pairs (closures, delete_props, json_roundtrip,
  nested_arrays, object_keys, split_join, string_reads).

The counts of the 57 existing benchmarks moved only down or not at all
(none slower than 3%), matching D-140's figures on this toolchain:
`properties` -39%, `accessors` -36%, `deep_unwind` -17%, `unwind` -17%,
`recursion` -15%, `loop_with_calls` -14%, `generators` -12%. All
`_n`/`_2n` pairs scale linearly (1.92x to 2.06x).

## What it builds on

D-015 (the benchmark gate), D-066 (scaling pairs), D-136 (built-in
benchmarks), D-140 (the merge that left this for later). No new
decision: no decision number was free in D-125 to D-139, and none was
needed.

## Gate

All steps pass on this branch: fmt, clippy, `cargo test --release`,
Test262, the differential corpus on Node (170 match) and on FerroJS
(139 match, 12 pending, 19 skipped, 0 differ), fuzz smoke (26 targets),
the benchmark step (92 benchmarks, 0 slower), dispatch-flat, Miri
(skipped locally; `ferrojs-core` unchanged), cargo-deny. CI on the
branch: run 52596041015, success. No independent review: nothing here
touches `ferrojs-core`, `unsafe`, the GC or the JIT.

**Test262:** 36473 passing (+0, no regressions).

## Merging

Only this file and the baseline change. If `main` gains benchmarks or
speed changes before this is merged, re-run `tools/bench.sh check --write`
with rustc 1.100.1 / valgrind-3.22.0 instead of merging the file as is.
