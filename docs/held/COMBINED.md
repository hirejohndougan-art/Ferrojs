# Held Phase 1 tasks, combined

Branch `hold/combined`, from `main` at 073fc6a. Not merged: only
John lifts the merge hold. Run finished 2026-12-24 06:07 UTC

## Included: 16 of 17 tasks

| Task | Branch commit |
| --- | --- |
| 1.12b | d2618d0 |
| 1.12c | 3320f5f |
| 1.12d | 841295a |
| 1.12e | 83b5550 |
| 1.12f | 9e4b7ac |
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

- **1.12g** (async functions): in progress on `hold/1.12g` (a86cbbf), not
  HELD yet. It is the last of the 17. It moves `ARGS_MAP` to header bit 15
  (its D-099); here the flags are laid out as in D-130, so take D-130's.
  Its new ops also need padding ops removed (D-098).

## Gate

Run in this environment: fmt, clippy, tests, Test262, both differential
runs, fuzz smoke, bench (baseline re-measured, D-130), dispatch-flat and
cargo-deny pass. Miri was skipped here (no nightly; `ferrojs-core` is
unchanged against `main`) and passed in CI run 51521344069.

**CI's bench job fails on this branch.** CI has another Valgrind version,
so the script compares with `main` instead of the stored baseline and sees
all lanes' costs added up: 12 benchmarks are more than 3% slower than
`main`, the worst `global_strings` at +29% (the next is `index_grow` at
+8%). It will also fail on `main` after a merge until `main` holds this
code. The other CI jobs pass (macOS and Windows run only weekly or on
demand, so not on this branch).

Two independent reviews. The first found a refused `delete` that ended an
argument's mapping and three tests this run had overwritten by mistake;
both are fixed. The second, on the fixes, found nothing serious.

## Test262

35811 passing, against 12313 on `main` (+23498). No id from the baseline
of `main` or of any included branch is lost, except the five John allowed
on 2026-12-23 (D-096), which only `hold/1.12d` had:
`language/eval-code/direct/non-definable-global-var.js:default`,
`language/eval-code/indirect/non-definable-global-var.js` (`:default`,
`:strict`) and `staging/sm/extensions/shareddataview.js` (`:default`,
`:strict`).

## For John

- **D-098** (from 1.12f) changes how the dispatch gate step is built: the
  unused padding ops fill the opcode space (139 here) instead of being a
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
- Anonymous functions as simple parameter defaults or under computed
  object-literal keys get an empty `name`.
- An anonymous class as the value of a computed class field gets its name
  too late (from 1.12e).
- `super[key] op= v` with a `null` super base converts the key before the
  TypeError (Node does too).
- `global_strings` is slower through hash collisions (D-130); deleting
  many elements of a sealed object is quadratic.
- `hold/1.12e` reported one unexplained segmentation fault in a Test262
  run. No run of either combine showed one.
- The `hold/side-*` branches are not among the 17 tasks and were not
  combined.
- The reviewers were asked for as "opus"; this session is configured for
  Opus 5.6, not 5.5, so they may have run on that.
