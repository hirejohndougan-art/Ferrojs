Status: HELD

# side-scaling-more: five more scaling workloads, all linear

Branch `hold/side-scaling-more`, from `origin/main` at 0ee91f9 (the
D-140 merge). Run of 2026-12-30 03:12 UTC (scheduled autopilot, merge
hold). A side task (step 3b): all 17 Phase 1 lane tasks were HELD and no
lane branch had stopped.

## What was built

Five new `_n`/`_2n` pairs (1,000 / 2,000) in
`crates/ferrojs-bench/benches/scaling.rs` (task 1.16's linear-scaling
check, D-066), for paths on `main` that neither main's 17 workloads nor
`hold/side-scaling-traps`' nine reach:

| Workload | What it covers | 2N/N |
| --- | --- | --- |
| `object_copy` | `Object.assign` of `n` properties twice, `getOwnPropertyNames`, `Object.freeze` (an attribute change per property), `isFrozen`, a descriptor through `JSON.stringify` | 2.00x |
| `string_case` | a two-byte string of `4n+1` units through `toUpperCase`, `toLowerCase`, `trim`, `split`, `slice`/`concat`/`substring`, `at`, `indexOf` | 1.99x |
| `sparse_array` | an array with a hole at every odd index: `forEach`, `indexOf` of a missing value, `join`, `filter`, `in` | 1.99x |
| `char_codes` | `String.fromCharCode.apply` and `String.fromCodePoint(...)` over `2n` code points (half astral), walked with `codePointAt` | 1.98x |
| `yield_star` | `2n` values through two levels of `yield*`, drained by `next()`, plus a spread of a delegating generator | 2.00x |

All five are linear, so nothing is added to `conformance/scaling-known.txt`;
they guard these paths against future quadratic changes. Each source was
extracted from the Rust literal and run on FerroJS and Node 22 at both
sizes; the results match (`object_copy` 2068 / 4068, `string_case`
25141 / 50284, `sparse_array` 504888 / 2010888, `char_codes` 5000 /
10000, `yield_star` 999500 / 3999000). Wall-clock at 8k/16k/32k with the
CLI also doubles.

The workloads avoid what `main` can't run yet: `for-in` and `for-of`
statements, object spread, and `String.prototype.replace` (it throws:
it needs RegExp).

`conformance/bench-baseline.txt` was rewritten by `tools/bench.sh check
--write`: the 10 new counts, plus the 35 benchmarks main's baseline was
missing since the D-140 merge (the same ones `hold/side-bench-baseline`
adds; the counts come from the same toolchain, so the two branches
should agree or differ only by these new lines).

## Tried and dropped (no code kept)

A speed fix for handle validation (`Heap::is_live_cell` is ~15% of an
accessor loop: 4M calls, ~74 instructions each). Two attempts made the
counts worse, so neither is on this branch:
- `#[inline]` on the cage reads/writes and `Heap::cell_size` /
  `is_live_cell`: +26% (accessor loop) and +31% (property loop);
- a one-chunk fast path in `Cage::is_accessible`: +5% and +8%.
Both shift LLVM's inlining in the interpreter's `run_loop`. A real fix
needs a cheaper handle check designed for it (D-139 rejected an
unchecked handle for now); that is `ferrojs-core` work with Miri and a
review, and may need a decision.

## What it builds on

D-015 (instruction-count benchmarks), D-062 and D-066 (scaling check),
task 1.16. No new decision (D-125 to D-139 are all taken on hold/
branches).

## Gate (2026-12-30, this sandbox: rustc 1.100.1, valgrind-3.22.0, Node 22.24.0)

- `cargo fmt --all --check`: ok
- `cargo clippy --all-targets -- -D warnings`: ok
- `cargo test --release`: ok
- Test262: 36473 passing, 0 newly passing, 0 regressions
- differential: node vs node 170/170 match; ferrojs 139 match, 0 differ,
  12 pending, 19 skipped
- `tools/fuzz.sh smoke`: 26 targets, no crash
- `tools/bench.sh check --write`: 102 benchmarks, 0 slower than 3%,
  0 missing; every scaling pair linear
- `tools/dispatch-flat.sh`: ok
- `tools/miri.sh`: skipped here (no nightly), `ferrojs-core` unchanged
- `tools/deny.sh`: ok

No independent review: nothing touches `ferrojs-core`, `unsafe`, the GC
or a `(risky)` task (AUTOPILOT step 10).
