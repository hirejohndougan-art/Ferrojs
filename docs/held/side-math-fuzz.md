Status: HELD

# Side task: `math_builtins` fuzz target

Branch `hold/side-math-fuzz`, built on `main` at `0631f4e` (2026-12-24,
"Record the merge of the held Phase 1 work (D-135)"). Run of 2026-12-26.

## What was built

`fuzz/fuzz_targets/math_builtins.rs` (plus its `[[bin]]` entry and a row
in `fuzz/README.md`): the 36 `Math` functions of task 1.13h (D-120),
called from scripts and checked against a model written separately from
ECMA-262 §21.3.2. Nothing else changed; no engine code was touched.

Each input is up to 24 calls. A call picks a function, a call form
(direct, `call`, `apply`, a spread, or `(0, Math.f)(...)`) and up to 12
arguments: any f64 bits, a table of edge values (signed zeros, the
infinities, NaN, rounding ties, the binary16 and binary32 limits and
halfway points, int32/uint32 limits), strings with known StringToNumber
values, booleans, `null`, `undefined`, symbols, and objects whose
`valueOf` (or `toString` after an object-returning `valueOf`) reports to
the host and returns a number or throws.

Per call it checks:

- which arguments are converted and in what order, and that conversion
  stops at the first throw (unary functions: the first argument only;
  `atan2`, `pow`, `imul`: two; `max`, `min`, `hypot`: all, before looking
  at any value; `random`: none);
- the thrown value (a symbol argument is a TypeError);
- the result: bit for bit for the exactly specified functions (`abs`,
  `ceil`, `floor`, `trunc`, `round`, `sign`, `sqrt`, `fround`,
  `f16round`, `clz32`, `imul`, `max`, `min`; `fround` and `f16round`
  share one rounding routine written in the target), every special value
  the spec lists exactly for the approximated ones (including
  Number::exponentiate's and `atan2`'s tables), and other approximated
  results within a few ulps of Rust's `f64` methods (`hypot` of n
  arguments against a chain of two-argument `hypot`s). `random` must be
  in [0, 1).

All inputs share one engine (4 MiB heap, small stack): engine setup is
most of a short input's cost. There is no GC stress mode: under stress
the engine's own built-in setup takes about a second per input, which
cut throughput from ~4,000 to ~20 inputs a second; the `gc_stress` and
`gen_script` targets already collect during calls and `valueOf`.

## Does it find bugs?

No bug in `main`'s `Math` turned up: about 800,000 inputs at full speed
(a 5-minute run of ~495,000, plus shorter ones) and a few thousand
earlier at the slow rate. To check that the target can find one, five bugs were planted one
at a time in a scratch copy of `math.rs`; each was caught, the first
four within 45 seconds and the last within 2 minutes:

1. `round` breaking ties toward zero (`>` instead of `>=`);
2. `max` without the +0/-0 rule;
3. `hypot` returning NaN before checking for an infinity;
4. `atan2` converting `x` before `y`;
5. `f16round` rounding through binary32 first (double rounding).

## Gate (all on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`: pass
- `cargo test --release`: pass, 0 failures
- Test262: **36,333 passing**, 0 newly passing, 0 regressions (baseline
  unchanged)
- Differential: node vs node 64/64 match; ferrojs 55 match, 0 differ,
  4 pending, 5 skipped (unchanged)
- `tools/fuzz.sh smoke`: pass, all 17 targets (`math_builtins` ~52,000
  inputs in 10 s)
- `tools/bench.sh check --write`: pass, 54 benchmarks, none slower. The
  rewritten counts moved by at most 0.02% (machine noise; no benchmarked
  code changed), so the baseline file was left as it was to spare the
  combining run a conflict.
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: passes as skipped (no nightly here; `ferrojs-core`
  unchanged against `origin/main`)
- `tools/deny.sh`: pass

No decision entry was needed. No independent review was needed (AUTOPILOT
step 10): no `ferrojs-core`, `unsafe`, GC or JIT change.

## Merging

Conflicts only in `fuzz/Cargo.toml` and `fuzz/README.md` with other
branches that add fuzz targets (`side-sort-fuzz`, `side-string-fuzz`):
keep every `[[bin]]` entry and every row.
