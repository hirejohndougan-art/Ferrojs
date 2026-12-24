Status: HELD

# Side task: control-flow and closure benchmarks (hold/side-control-bench, D-132)

Run of 2026-12-24 09:12 UTC (scheduled autopilot, merge hold). Every lane
task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD, so no lane needed
taking over; this run took a side task: benchmarks for code already on
main that had none.

## What was built

- `crates/ferrojs-bench/benches/control.rs`: a new gungraun group
  `control` with ten workloads, each one strict function `f(n)` with the
  setup outside the measured part:
  `throw_catch_n/_2n` (construct, throw and catch a `TypeError`),
  `throw_value` (throw a primitive every other iteration), `finally`
  (left normally and by `continue`), `closures` (a fresh arrow capturing
  the loop's per-iteration `let`), `upvalues` (an inner function reading
  and writing a captured `let`), `recursion` (naive `fib(15)`, 1,973
  calls), `unwind` (throw from nine frames down, 200 times),
  `deep_unwind_n/_2n` (one throw through 400 / 800 frames).
- `crates/ferrojs-bench/src/control.rs`: the sources, sizes and expected
  results (each checked against Node.js 22), plus unit tests that run every
  workload on the engine and check its result, and that every `_2n` has a
  matching `_n` at half the size.
- `conformance/bench-baseline.txt`: the ten new counts (the other counts
  moved by at most 0.01%, rewritten by `tools/bench.sh check --write`).
- `docs/DECISIONS.md`: D-132.

## What it builds on

origin/main at 073fc6a (1.6c try/catch/finally, 1.6d nested functions and
closures, 1.10a function objects, 1.10c error objects, 1.16 the scaling
check). Touches only `crates/ferrojs-bench` (one line in `lib.rs`, one
`[[bench]]` in `Cargo.toml`), the bench baseline, and docs. No
`ferrojs-core`, no `unsafe`, so no independent review was needed
(AUTOPILOT step 10).

Combining with other held branches: `hold/side-string-compare` also adds a
`[[bench]]` to `crates/ferrojs-bench/Cargo.toml`, and every branch that
touches benchmarks rewrites `conformance/bench-baseline.txt`; keep both
sides and re-run `tools/bench.sh check --write` on the combined tree.

## Gate result (all passed, 2026-12-24)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --release`: pass.
- Test262: **12,313 passing**, 0 newly passing, 0 regressions (no engine
  change).
- Differential: node vs node 17/17 match; ferrojs vs node 2 match,
  0 differ, 1 pending, 14 skipped (unchanged).
- `tools/fuzz.sh smoke`: every target ran 10 s, no crash.
- `tools/bench.sh check --write`: 37 benchmarks, 0 slower than 3%; both
  new scaling pairs are linear (`throw_catch` 2.00×, `deep_unwind`
  1.96×, limit 2.2×).
- `tools/dispatch-flat.sh`: all within ±0.06%.
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (nightly can't be
  installed here: static.rust-lang.org is blocked by the network policy).
- `tools/deny.sh`: advisories, bans, licenses, sources ok.

## What the numbers show (for a later speed task)

Instructions per iteration, from the new counts (`loop_with_calls`, a
plain call per iteration, is about 3,100):

| Workload | per iteration |
| --- | --- |
| throw_catch (new `TypeError`, throw, catch) | ~13,300 |
| closures (create an arrow, call it) | ~12,300 |
| unwind (9 calls + throw + catch) | ~24,400 |
| upvalues (call reading/writing a captured `let`) | ~4,800 |
| finally | ~2,400 |
| throw_value (half the iterations throw a primitive) | ~1,300 |

Creating a closure costs about four plain calls, and building the `Error`
object dominates the cost of a throw (a primitive throw is cheap). Both
are candidates for a later speed task; nothing here changes engine code.
