# Held Phase 1 tasks, combined

Branch `hold/combined`, from `main` at 073fc6a. Not merged: only
John lifts the merge hold. **Run in progress** since 2026-12-24 05:23 UTC
(1.12d, 1.12c and 1.12f being added; the text below is the last run's).

## Included: 13 of 17 tasks

| Task | Branch commit |
| --- | --- |
| 1.12b | d2618d0 |
| 1.12e | 83b5550 |
| 1.13a | 4708aa1 |
| 1.13b | cbd6576 |
| 1.13c | c808b42 |
| 1.13d | 5df2a22 |
| 1.13e | 2053e72 |
| 1.13f | 4e97679 |
| 1.13g | 52f4175 |
| 1.13h | be94f6e |
| 1.13i | 0d1d065 |
| 1.14 | 3034148 |
| 1.15 | e79f09c |

## Not included

- **1.12d** (841295a, HELD): left out. Together with 1.13a
  it loses five Test262 ids in its baseline, and no test may be lost. Its
  merge was not resolved or tested here.
- **1.12c** (3320f5f): became HELD while this run was working. It contains
  1.12d, so the same five ids go with it. Not merged or tested here.
- **1.12f**: in progress on its branch. **1.12g**: no branch yet; it needs
  1.12f.

## Question for John

May these five ids leave the Test262 baseline when 1.12d joins?

- `language/eval-code/direct/non-definable-global-var.js:default`
- `language/eval-code/indirect/non-definable-global-var.js` (`:default`, `:strict`)
- `staging/sm/extensions/shareddataview.js` (`:default`, `:strict`)

They pass on `hold/1.12d` only because `Object` does not exist there: each
test's guard fails and it checks nothing. With `Object` present they reach
`eval`, `SharedArrayBuffer` and `DataView`, which are not built yet. `main`
does not pass them either.

`docs/held/1.12c.md` says John already allowed this on 2026-12-23. This run
did not act on that: its own instructions say no test from a held branch
may be lost, and a note in a file cannot change them. Once John confirms in
his chat or changes this task's rule, 1.12d and 1.12c can join.

## Gate

Run on the final code in this environment: fmt, clippy, tests (382),
Test262, both differential runs, fuzz smoke, bench, dispatch-flat and
cargo-deny pass. Miri was skipped here (no nightly; `ferrojs-core` is
unchanged against `main`) and passed in CI run 51508840303.

**CI's bench job fails on this branch.** CI has another Valgrind version,
so the script compares with `main` instead of the stored baseline and sees
all lanes' costs added up: 10 benchmarks are more than 3% slower than
`main`, the worst `global_strings` at +9.4%. Each lane accepted its own
part, and D-129 lists the totals. The other CI jobs that ran pass (macOS
and Windows run only weekly or on demand, so not on this branch).

Two independent reviews of the merge resolutions and fixes found nothing
serious; their fixable findings are fixed.

## Test262

27142 passing, against 12313 on `main` (+14829). No id from the
baseline of `main` or of any included branch is lost.

## Open problems

- An anonymous class as the value of a computed class field gets its name
  too late: `class A { static [k] = class { static name = 'f' } }` gives
  the wrong `name`, and a frozen class there throws (from 1.12e).
- `super[key] op= v` with a `null` super base converts the key before the
  TypeError (Node does too).
- Spread uses the array fast path whatever `Symbol.iterator` says; 1.12c
  has the iterator protocol.
- Spread in `super(...)` is still refused at compile time.
- `hold/1.12e` reported one unexplained segmentation fault in a Test262
  run. The five full runs of this combine did not show one.
- Only header flag bit 15 is free; 1.12d and 1.12c want two (D-129).
- The `hold/side-*` branches are not among the 17 tasks and were not
  combined.
- The subagents were asked for as "opus"; this session is configured for
  Opus 5.6, not 5.5, so the reviews may have run on that.
