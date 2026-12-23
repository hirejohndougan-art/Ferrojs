Status: HELD

# Side task: `string_ropes` fuzz target

Branch: `hold/side-rope-fuzz` (from `origin/main` at 073fc6a). Built by a
scheduled autopilot run on 2026-12-22 under John's merge hold; not merged.

## What was built

- `fuzz/fuzz_targets/string_ropes.rs`: a libFuzzer target that drives the
  string module of `ferrojs-vm` (`alloc_units`, `atom_units`, `concat`,
  `flatten`, `unit_at`, `units`, `len`, `is_rope`, `needs_flatten`) with a
  random sequence of operations (flat Latin-1 and UTF-16 strings with lone
  surrogates, atoms, `a + b`, `a += b`, `a = b + a`, flatten, indexed and
  full reads) and checks every read against a plain `Vec<u16>` model.
  It also checks `concat`'s shape rules: an empty side returns the other
  side's cell, results under `MIN_ROPE` are flat, longer ones are
  unflattened ropes; a flattened rope stays a rope cell and reads the same.
  The input chooses GC stress mode (a collection at every allocation),
  and the heap verifier and poisoning are always on; a verified full
  collection at the end sweeps every rope. Lengths are capped at 4,096
  units and 64 live strings; running out of heap ends the input.
- `fuzz/Cargo.toml` / `fuzz/Cargo.lock`: the new target, plus path
  dependencies on `ferrojs-core` and `ferrojs-vm` (already in the graph
  through `ferrojs`; no new crates.io crates).
- `fuzz/README.md`: a row for the target.

## What it builds on

Task 1.17 (ropes, D-067) and the fuzz setup of D-014. It touches only
`fuzz/`, no engine code, so `ferrojs-core` is unchanged and no Miri run or
independent review was needed (AUTOPILOT.md step 10 does not apply). No
new decision.

Merge note: lane B's 1.13i adds a JSON fuzz target to the same
`fuzz/Cargo.toml`, `fuzz/Cargo.lock` and README table; the conflict is
append-only and resolves by keeping both.

## Gate (2026-12-22, on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -D warnings`: pass
- `cargo test --release`: pass, 0 failures
- Test262: 12,313 passing (baseline 12,313; 0 new, 0 regressions)
- Differential: node vs node 17/17 match; ferrojs 2 match, 1 pending,
  14 skipped, 0 differ
- `tools/fuzz.sh smoke`: all 6 targets pass (string_ropes 255k execs/10 s);
  extra runs of string_ropes: 60 s (740k execs) and 500 s (3.87M execs),
  no crashes
- `tools/bench.sh check --write`: 27 benchmarks, 0 slower than 3%. The run
  rewrote 9 counts by a few instructions of noise (no engine code changed);
  those were not committed, to keep the baseline free of conflicts with
  the lanes.
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped (no nightly; `ferrojs-core` unchanged)
- `tools/deny.sh`: advisories, bans, licenses, sources ok
