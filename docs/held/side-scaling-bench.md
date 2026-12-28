Status: HELD

# Side task: seven more scaling workloads (`hold/side-scaling-bench`)

Run of 2026-12-28 15:12 UTC (scheduled autopilot, merge hold). Every lane
task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD and no lane branch
had stopped, so this run took a side task (step 3b): more of the scaling
benchmarks task 1.16 (D-062, D-066) asks for, for Phase 1 code already on
`main` that no `_n`/`_2n` pair covered. No other branch touches
`crates/ferrojs-bench/benches/scaling.rs`.

## What was built

Seven new workload pairs in `crates/ferrojs-bench/benches/scaling.rs`
(14 benchmarks, all at N = 1,000 and 2N = 2,000):

| Workload | What it exercises |
| --- | --- |
| `object_keys` | `Object.keys` / `values` / `entries` over `n` named properties, each key read back |
| `delete_props` | `in` and `hasOwnProperty` on `n` properties, then `delete` of all of them |
| `string_reads` | a `+=`-built string read with `charCodeAt`, `slice`, `substring` at every position |
| `split_join` | `join(',')`, `split(',')`, `join('-')` over `n` numbers |
| `closures` | `n` closures over per-iteration `let` bindings, stored then called |
| `nested_arrays` | `n` pairs destructured, then `slice`/`concat`/`reverse`/`indexOf`/`includes` |
| `json_roundtrip` | `JSON.stringify` → `JSON.parse` → `JSON.stringify` of `n` keys |

Every workload's result was checked against Node.js (v22) at both sizes
before it went in: same values.

All seven are linear today (2N/N between 1.99x and 2.01x, limit 2.2x),
so `conformance/scaling-known.txt` is unchanged. From now on a change
that makes any of these paths quadratic (rehashing on every delete,
re-flattening a rope on every `charCodeAt`, copying the key list per
`entries` element, ...) fails the gate.

Checked and left out: `shift` and `unshift` in a loop are quadratic here
(about 4x per doubling), but so are they in Node.js at 100k–400k
elements, so they are not a FerroJS-specific trap; `for-in` and `for-of`
are not on `main` yet (they come with the held lane work).

## What it builds on

`origin/main` at `0631f4e` (the D-135 Phase 1 merge). No engine code
changed; no `ferrojs-core` change, so no Miri CI run is needed. No
decision entry: this is new benchmarks under D-066, and D-125 to D-139
are all used by other `hold/` branches.

## Gate (all passed on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`
- `cargo test --release`: 64 test binaries, all ok
- Test262: **36,333 passing**, 0 newly passing, 0 regressions
- `ferrojs-diff --engine node`: 64/64 match; `--engine ferrojs`: 55 match,
  0 differ, 4 pending, 5 skipped
- `tools/fuzz.sh smoke`: no crashes
- `tools/bench.sh check --write`: 68 benchmarks, 0 slower than 3%; the
  14 new counts written into `conformance/bench-baseline.txt`; scaling
  check passes
- `tools/dispatch-flat.sh`: ok
- `tools/miri.sh`: skipped (no nightly here; `ferrojs-core` unchanged)
- `tools/deny.sh`: advisories, bans, licenses, sources ok

No independent review: the change touches only a benchmark file and the
baseline (AUTOPILOT.md step 10 does not apply).
