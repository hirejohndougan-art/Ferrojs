# Held Phase 1 tasks, combined

Branch `hold/combined`, from `main` at 073fc6a. Not merged: only
John lifts the merge hold. Run finished 2026-12-24 07:00 UTC

## Included: all 17 tasks

| Task | Branch commit |
| --- | --- |
| 1.12b | d2618d0 |
| 1.12c | 3320f5f |
| 1.12d | 841295a |
| 1.12e | 83b5550 |
| 1.12f | 9e4b7ac |
| 1.12g | 56fdc86 |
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

## Gate

Every step was run here on the combined code and passes: fmt, clippy,
tests, Test262, both differential runs, fuzz smoke, bench, dispatch-flat
and cargo-deny. Miri was skipped here (no nightly; `ferrojs-core` is
unchanged against `main`) and passed in CI run 51530295483.

**CI's bench job fails on this branch.** CI has another Valgrind version,
so the script compares with `main` instead of the stored baseline and sees
all lanes' costs added up: 12 of 42 benchmarks are 3% to 8% slower than
`main` (list in D-131). The worst was +29% at the last combine. After a
merge CI compares `main` with itself, so it should pass again. The other
CI jobs pass. macOS and Windows run only weekly or on demand, so they have
not been tested on this branch.

Two independent reviews in this run. The first found one serious bug from
the 1.12g lane (`var f = async function () {}` could be called with `new`);
it is fixed, with a test. The second, on the fixes, found nothing serious.

## Test262

36313 passing, against 12313 on `main` (+24000). No id from the baseline
of `main` or of any of the 17 branches is lost, except the five John
allowed on 2026-12-23 (D-096), which only `hold/1.12d` had:
`language/eval-code/direct/non-definable-global-var.js:default`,
`language/eval-code/indirect/non-definable-global-var.js` (`:default`,
`:strict`) and `staging/sm/extensions/shareddataview.js` (`:default`,
`:strict`).

## For John

- **D-098** (from 1.12f) changes how the dispatch gate step is built: the
  unused padding ops fill the opcode space (135 here) instead of being a
  fixed 150, which no longer fit. The lane asked for John's look.
- **No task has these yet**, and much real code needs them: `for-of`
  loops, string iterators (`var [a] = 'x'`, `yield* 'ab'`) and spread in
  `super(...)`.

## Open problems

- An arrow using `this` in a class field initializer
  (`class A { f = () => this.x }`) is refused when compiling.
- `super` in arrows and `super.x` as a destructuring target are refused.
- Accessors on index keys (`get [1]() {}`, `defineProperty(o, 0, {get})`)
  fail; when they come, they must end an argument's mapping.
- Anonymous functions as simple parameter defaults, under computed
  object-literal keys, or assigned with `=`, `??=`, `||=` or `&&=` get an
  empty `name`.
- An anonymous class as the value of a computed class field gets its name
  too late (from 1.12e).
- `super[key] op= v` with a `null` super base converts the key before the
  TypeError (Node does too).
- Deleting many elements of a sealed object is quadratic.
- Async generators, `for await` and `Promise.all` and its siblings don't
  exist yet; other async gaps are listed in D-100.
- `hold/1.12e` reported one unexplained segmentation fault in a Test262
  run. No run of any combine showed one.
- The `hold/side-*` branches are not among the 17 tasks and were not
  combined.
- The reviewers were asked for as "opus"; this session is configured for
  Opus 5.6, not 5.5, so they may have run on that.
