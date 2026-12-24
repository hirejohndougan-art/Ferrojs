Status: HELD

# Side task: `gc_stress` fuzz target (2026-12-24)

Branch `hold/side-gc-stress-fuzz`, based on `origin/main` 073fc6a. Not
merged: merge hold (John, 2026-12-22).

## What was built

A new libFuzzer target, `fuzz/fuzz_targets/gc_stress.rs`, plus its
`[[bin]]` entry in `fuzz/Cargo.toml` and a row in `fuzz/README.md`. No
engine code changed.

The input bytes drive a small generator of allocation-heavy scripts that
use only what `main` already runs: object literals with getters, property
writes, indexed writes and deletes, string concatenation (ropes), closures
that capture and update state, `new` on an ordinary constructor, linked
chains of objects walked in a loop, identity comparisons (`===`) and thrown
values caught into variables. Loops are bounded (at most 4 iterations,
nesting depth 2), and every top-level statement runs in its own `try`. A
`dump` helper prints each value and the objects it reaches, two levels
deep.

Each script runs twice on fresh engines with a 2 MiB heap: once normally
and once with `gc_stress` (a collection before every allocation). The
property: the printed lines and the way the run ended (`Ok`, or the exact
`Error`) are identical. A handle the interpreter forgot to root shows up as
a different printout, a broken identity, a panic or a collector debug
assertion. The target also panics if the generator makes a script FerroJS
rejects as a syntax error or unsupported, so the generator stays inside
what the engine runs. Runs ending `Terminated` (1 s watchdog) or
`OutOfMemory` are not compared, since both depend on timing or on when the
collector runs. `GC_STRESS_FUZZ_SHOW=1` prints each generated script.

When later tasks land (array literals 1.12b, classes 1.12e, built-ins
1.13x), the generator can grow to cover them; `run_script` and `gen_script`
(side branch) cover arbitrary source, this one covers GC rooting with an
oracle.

## Builds on

`main` only: `ferrojs::Engine`, `Options::gc_stress` (1.3a/1.9) and the
fuzz setup of D-014. Independent of every lane and side branch; on combine,
the only overlap is the `fuzz/Cargo.toml` bin list and the `fuzz/README.md`
table, which other fuzz side branches also append to (keep every entry).

## Gate (all on this branch, 2026-12-24)

- `cargo fmt --all --check` (and `cargo fmt --check` in `fuzz/`): pass
- `cargo clippy --all-targets -- -D warnings`: pass
- `cargo test --release`: pass (303 tests, 0 failed)
- Test262: 12313 passing, 0 newly passing, 0 regressions (baseline unchanged)
- Differential, `--engine node`: 17 match; `--engine ferrojs`: 2 match,
  1 pending, 14 skipped, 0 differ
- `tools/fuzz.sh smoke`: pass, all 6 targets including `gc_stress`
  (about 1,100 inputs in 10 s); an extra 120 s run of `gc_stress` found
  nothing (10,345 inputs, 283 corpus units)
- `tools/bench.sh check --write`: pass, 27 benchmarks, none slower than 3%.
  The rewritten baseline differed only by measurement noise (under 0.03%,
  no engine code changed), so it was not committed.
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no nightly here)
- `tools/deny.sh`: advisories, bans, licenses, sources ok

No independent review: the change touches no `ferrojs-core`, `unsafe`, GC,
JIT or deoptimization code (AUTOPILOT.md step 10). No decision entry
needed.
