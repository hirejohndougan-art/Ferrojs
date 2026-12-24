Status: HELD

# Side task: end-to-end tests for the `jsdiff` command (hold/side-diff-cli)

Run of 2026-12-24 13:12 UTC (scheduled autopilot, merge hold). Every lane
task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD and none was stopped
(1.12d's newest commit says "lane stopped", but its held file is HELD), so
this run took a side task. Not merged, no pull request.

## What was built

`crates/ferrojs-diff/tests/cli.rs`: 17 tests that run the real `jsdiff`
binary on small corpora made in a temporary directory. The gate runs
`jsdiff` twice (D-013) and looks only at its exit status, but until now
only the library's comparison had tests; the wiring in `main.rs` had none.

- Usage and input problems exit with status 2: no arguments, `-h` /
  `--help`, unknown options, `--engine` / `--timeout` with a missing or bad
  value, an unknown engine, a path that doesn't exist, a corpus or file
  with no `.js` files (so an empty or mistyped corpus can't pass by testing
  nothing).
- Matching files exit 0 with the "ferrojs vs node" header and a summary
  whose counts add up; uncaught errors (runtime `TypeError`, early
  `SyntaxError`) compare by name and phase.
- A difference exits 1 and names the file relative to the corpus root
  (`dir/rand.js`), or by file name when a single file is given.
- `--engine node` compares two Node.js processes and catches a
  non-deterministic file.
- `pending.txt` (D-065): a listed file that still differs passes as
  pending; one that matches now fails; an entry for a missing file fails;
  `--engine node` ignores the list; a directory named `pending.txt` is not
  a list.
- Several roots run together; a script that never ends is reported as
  "engine timed out" within a bounded time (the interrupt flag works, no
  5 s grace wait).

A guaranteed difference comes from `Math.random()`, which differs between
any two engines or Node processes whatever FerroJS supports, so the tests
don't break as FerroJS gains features. Node-dependent tests skip when
`node` is missing, like `tests/corpus.rs`.

## Builds on

`origin/main` at 073fc6a. Tests only: no engine or harness code changed,
so it doesn't conflict with any lane branch or `hold/combined`.

## Gate

All steps pass on the branch: fmt, clippy `-D warnings`, `cargo test
--release` (0 failures; the new suite passed 3 times in a row), Test262,
both differential runs (node: 17/17 match; ferrojs: 2 match, 1 pending,
14 skipped, 0 differ), fuzz smoke (5 targets), bench check (27 benchmarks,
none slower than 3%; noise-level counts written to the baseline as the
gate does), dispatch-flat, Miri (skipped: no nightly here and
`ferrojs-core` unchanged), cargo-deny.

No independent review needed (AUTOPILOT step 10: no risky task, no
`ferrojs-core`, `unsafe`, GC or JIT change). Decisions: none.

## Test262

12313 passing (unchanged; 0 newly passing, 0 regressions).
