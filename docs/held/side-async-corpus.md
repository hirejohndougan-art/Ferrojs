Status: HELD

# Side task: async-function differential corpus (`hold/side-async-corpus`)

Run of 2026-12-29 (scheduled autopilot, merge hold in force). Every lane
task (1.12b–1.15) was already HELD, so step 3a had nothing to take over;
this is a step 3b side task.

## What was built

Two new `tests/diff/async/` files, tests only (no engine code changed):

- `async-functions.js` (~250 lines): the forms (declaration, expression,
  arrow, object and class methods, static, `super` calls); what an async
  function is (`length`, `name`, no `prototype`, its own prototype object
  whose prototype is `Function.prototype`, `new` throws `TypeError`, a
  fresh promise per call); errors before the first `await` (a throwing
  parameter default, a failed parameter destructuring, a throw in the
  body) reject the promise instead of throwing; `this` and `arguments`
  captured by async arrows; `await` on good, throwing, resolve-then-throw
  and getter thenables; a native promise awaited without a `then` lookup,
  and a promise whose `constructor` was replaced treated as a thenable;
  labelled `break`/`continue`, `switch` fall-through and `do`/`while`
  across awaits; `finally` that awaits, and a `finally` `return` that wins
  over a throw; `await` inside computed keys, destructuring defaults,
  templates, arithmetic, conditionals, call arguments and spread; three
  interleaved workers; async recursion.
- `async-ticks.js`: the exact job count of each kind of `await` and
  `return` (native promise, plain value, thenable, pending promise, async
  call, returning a promise or thenable from an async function, a
  rejected promise in `try`, `new Promise(r => r(p))` vs
  `Promise.resolve(p)`), numbered by a ticker job chain.

Both match Node.js 22 line for line on this branch.

## Gaps found (left out of the corpus, not fixed here)

- `for (... of ...)` is refused by the compiler on `main` ("not supported
  by FerroJS yet: for-of"), and no roadmap task or hold/ branch adds it.
  Object spread (`{...x}`) is refused the same way. The corpus uses an
  index loop and a plain property instead. Worth a roadmap task when the
  hold lifts.
- The global `Function` is missing (`typeof Function` is `undefined`), so
  the corpus reaches `Function.prototype` through
  `Object.getPrototypeOf(function () {})`. Reading the missing global
  throws `ReferenceError` with the message "a name is not defined", which
  does not name the binding.
- Names of computed-key methods (`async ['a' + 'b']() {}`) come out empty
  on `main`; `hold/side-generator-corpus` and `hold/side-symbol-corpus`
  already fix computed-key names, so this file does not print them.

## Builds on

`main` at 0631f4e (the recorded merge of the held Phase 1 work, D-135):
async functions (1.12g), Promise and the job queue (1.14), classes
(1.12e), destructuring (1.12c).

## Gate

All steps pass on this branch: fmt, clippy, `cargo test --release`,
Test262, diff with `--engine node` and `--engine ferrojs` (66 files: 57
match, 0 differ, 4 pending, 5 skipped), fuzz smoke, bench check (54
benchmarks, none slower than 3%), dispatch-flat, Miri (skipped locally:
no nightly; `ferrojs-core` unchanged, so no CI Miri run needed), deny.
The bench `--write` only moved counts by noise (±0.05%) on a tests-only
change, so the baseline was left as it is on `main` to avoid conflicts
with the other held branches. No independent review: no core, unsafe,
GC or JIT code changed (AUTOPILOT.md step 10). No decision entry needed.

## Test262

36,333 passing (0 new, 0 regressions against the baseline).
