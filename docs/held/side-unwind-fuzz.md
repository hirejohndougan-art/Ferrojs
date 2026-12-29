Status: HELD

# side-unwind-fuzz: `control_unwind` fuzz target

## What was built

A libFuzzer target, `fuzz/fuzz_targets/control_unwind.rs` (registered in
`fuzz/Cargo.toml`, listed in `fuzz/README.md`). The other script fuzzers
(`run_script`, `gen_script`, `gc_stress`) only check that the engine
doesn't crash and that garbage collection doesn't change the output.
None of them knows what the right output is. This target does, for
control flow:

- It generates a function `f` from a small grammar:
  - nested `try`/`catch`/`finally`, with and without a catch binding;
  - labelled blocks, labelled and unlabelled `for (let ...)`, `while`
    and `do ... while` loops of 1–3 iterations;
  - `switch` with fall-through (`default` anywhere, sometimes
    labelled), on a constant or a loop counter;
  - `if` on a loop counter;
  - `break` and `continue`, with and without a label, to any target in
    scope (including from inside `finally`, which replaces a pending
    throw, return or jump);
  - `return`, `throw`, and a throw from a called function.
- Each statement prints its own id. The script ends by printing what
  `f` returned or threw.
- The expected trace comes from a Rust model of the spec's completion
  records: the `try` statement (§14.15.3), LoopContinues (§14.7.1.1),
  LabelledEvaluation (§14.13.4) and CaseBlockEvaluation (§14.12.4).
- The run fails on any difference, and on any engine error. Every
  generated script ends within a few hundred steps, so a run the 2 s
  watchdog stops also fails: it means a jump looped forever.

How it was checked:

- **Against Node:** the model's expected output matched Node 22 on
  7,005 generated scripts (two batches, before and after the review
  fixes), with 0 differences.
- **Against FerroJS on `main`:** no differences. That covers about 7,700
  plus 5,500 runs of 60 s each, a clean 60 s run (9,551 runs) after the
  planted-bug check below, and the 10 s smoke step.
- **Can it fail?** A planted bug in the model (a `return` that an
  abrupt `finally` doesn't override) was caught within seconds.

`for ... of` is not on `main` yet (the first version of the generator
used it and got `Unsupported`). When the `for-of` task lands, a loop over
a generator whose `finally` prints would add IteratorClose to the
grammar.

Only `fuzz/` changed: no engine code, no `ferrojs-core`, no decision
entry. D-125 to D-139 are all taken by other `hold/` branches, and none
was needed.

## Builds on

`origin/main` at 0631f4e (the merged Phase 1 work, D-135). It touches
`fuzz/Cargo.toml` and `fuzz/README.md`, like the other held fuzz
branches (side-callback-fuzz, side-math-fuzz, ...). When combining, keep
every `[[bin]]` entry and README row.

## Review

One independent review (Opus 5.5) of the model against the four spec
algorithms and the generator's validity found nothing serious. It also
cross-checked 3,000 scripts against Node. Its three findings are fixed
in the second commit:

- **Medium:** timeouts were skipped, which would hide a jump that loops
  forever.
- **Low:** a top-level `return` ended one script in eight at once.
- **Low:** labelled switches were missing.

AUTOPILOT step 10 doesn't require a review here (no `ferrojs-core`,
`unsafe`, GC or JIT change). It was done because the model is the
oracle.

## Gate (2026-12-29)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`:
  pass. `fuzz/`: `cargo fmt --check` and clippy with `-D warnings` pass.
- `cargo test --release`: pass, 0 failures.
- Test262: **36333 passing**. 0 newly passing, 0 regressions; the
  baseline is unchanged.
- Differential corpus:
  - node vs node: 64 match;
  - ferrojs: 55 match, 0 differ, 4 pending, 5 skipped.
- `tools/fuzz.sh smoke`: pass, all 17 targets (16 on `main` plus
  `control_unwind`), no artifacts.
- `tools/bench.sh check --write`: pass, 54 benchmarks, none slower than
  3%. The counts moved by noise only, so the baseline was left as on
  `main` (no engine code changed).
- `tools/dispatch-flat.sh`: pass.
- `tools/miri.sh`: skipped (no nightly here). That is allowed because
  `ferrojs-core` is unchanged.
- `tools/deny.sh`: advisories, bans, licenses and sources ok.
