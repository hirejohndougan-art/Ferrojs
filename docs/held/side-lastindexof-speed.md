Status: HELD

# side-lastindexof-speed: `String.prototype.lastIndexOf` searches in place from the end

Branch `hold/side-lastindexof-speed`, from `origin/main` at 0ee91f9
(2026-12-29, after the D-140 merge). Side task (autopilot run
2026-12-30 01:12 UTC); no lane task was stopped or stale, all 17 are HELD.

## What was wrong

`lastIndexOf` on a string went through the generic `method` path: it
copied the whole receiver, then `last_index_of` made reversed copies of
the haystack and the needle, on every call. A backward scan
(`i = s.lastIndexOf(x, i - 1)` in a loop) was therefore quadratic. On
main's CLI, a scan of a 40,000-unit string with 20,000 matches took 9.6 s
at 20,000 units and 38.1 s at 40,000 units; on this branch, 0.06 s and
0.09 s.

## What was built

- `crates/ferrojs-vm/src/builtins/string_methods.rs`: a primitive string
  receiver takes the in-place path `indexOf` already uses (the receiver is
  in a register, kept, flattened once). Conversions keep the spec order
  (§22.1.3.11 steps 3-6: ToString of the search string, then ToNumber of
  the position, NaN meaning +∞). The 64 candidates nearest the start
  position are checked in place, so a near match costs no copy; otherwise
  one bulk copy of the head the remaining candidates cover. String
  objects and other receivers still use the generic path.
- `last_index_of` scans backwards in place and stops at the first match
  from the end (naive for needles of up to 4 units, KMP on the reversed
  needle otherwise); it no longer copies the haystack.
- Unit tests against a brute-force search for every start position and
  14 needles, plus a single-match check (`string_methods::tests`).
- `tests/diff/strings/last-index-of.js`: backward scans, a match far
  before the in-place window, NaN/±Infinity/negative/fractional positions,
  empty needles, conversion order, String objects, number and boolean
  receivers, ropes, and the TypeError for `null`. Matches Node.
- `crates/ferrojs-bench/benches/scaling.rs`: new `last_index_scan`
  workload (a 2N-unit string scanned from the end with one match per two
  units, then a long needle found only at the start): 11,093,478 →
  22,082,176 instructions, 1.99x. Main's code would fail this pair.

No decision entry: this is an implementation change inside accepted
designs (D-076 for the String built-ins, D-067 for flattening ropes).
`ferrojs-core` is unchanged.

## Builds on

Task 1.13e (String built-ins, D-076), the in-place `indexOf` path, and
the scaling benchmarks of task 1.16 (D-066).

## Gate (2026-12-30, this run)

- `cargo fmt --all --check`: pass
- `cargo clippy --all-targets -- -D warnings`: pass
- `cargo test --release`: pass
- Test262: 36,473 passing, 0 newly passing, 0 regressions (baseline
  unchanged)
- Differential, `--engine node`: 171 files, 171 match
- Differential, `--engine ferrojs`: 171 files, 140 match, 0 differ,
  12 pending, 19 skipped (one more match than main: the new file)
- `tools/fuzz.sh smoke`: pass, no crashes
- `tools/bench.sh check --write`: 94 benchmarks, 0 slower than 3%;
  baseline rewritten on this toolchain (rustc 1.100.1, valgrind 3.22.0)
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped locally, `ferrojs-core` unchanged against
  origin/main (allowed by D-016)
- `tools/deny.sh`: advisories, bans, licenses, sources ok

No independent review: the change touches no `ferrojs-core`, `unsafe`,
GC, JIT or deoptimization code (AUTOPILOT.md step 10).
