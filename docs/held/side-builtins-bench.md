Status: HELD

# Side task: built-in library benchmarks (hold/side-builtins-bench, D-136)

## What was built

- `crates/ferrojs-bench/benches/builtins.rs`: a new `builtins` group of
  ten instruction-count workloads for Phase 1 built-ins that no
  benchmark measured: `json_stringify_n/_2n`, `json_parse_n/_2n` (scaling
  pairs, D-066), `sort_compare`, `sort_default`, `string_methods`,
  `object_reflect`, `math`, `number_format`.
- `crates/ferrojs-bench/src/builtins.rs`: the workloads' sources, sizes
  and expected results, with a unit test that runs each one and checks
  the number it returns against Node.js (a workload that throws or hits
  an unfinished built-in fails `cargo test` instead of being timed), and
  a test that the `_n`/`_2n` pairs match.
- `conformance/bench-baseline.txt`: the ten new counts (64 benchmarks).
- `docs/DECISIONS.md`: D-136.

## What it builds on

`main` at 0631f4e (all Phase 1 lanes and side branches, D-135). Only
`ferrojs-bench` files and the bench baseline change; no engine code.

## Seen while measuring (not changed)

A global name read (`Math`, `JSON`, `Object`) costs about 2,600
instructions in `rt_load_name`: `name_key` copies the name's units into a
new `Vec` and hashes them for the script-lexical lookup. That is about
half of the `math` workload. Keying the lexical lookup by atom needs the
atoms of lexical bindings kept alive; noted in D-136 for a later task.
`object_reflect` (about 525,000 instructions per iteration for
`keys`/`values`/`entries`/`assign` over 16 properties) is the next most
expensive per call.

## Gate (2026-12-24, on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`: pass
- `cargo test --release`: pass (64 test binaries)
- Test262: 36333 passing, 0 newly passing, 0 regressions
- jsdiff: node vs node 64/64 match; ferrojs 55 match, 0 differ, 4 pending, 5 skipped
- `tools/fuzz.sh smoke`: pass (16 targets)
- `tools/bench.sh check --write`: 64 benchmarks, 0 slower than 3%; both
  new JSON pairs linear (2.00x, 1.99x)
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged
- `tools/deny.sh`: advisories, bans, licenses, sources ok
- Independent review: not required (no `ferrojs-core`, `unsafe`, GC or
  JIT code; AUTOPILOT.md step 10)
