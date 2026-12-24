Status: HELD

# side-errors-corpus: a differential corpus for exceptions and error objects

Branch `hold/side-errors-corpus`, built on `origin/main` at
`3b0d9b1` (no lane branch needed). Side task under the merge hold.

## What was built

Nine new `tests/diff/` files about errors, an area the corpus barely
reached (before this, `jsdiff --engine ferrojs` matched only 2 of 17
files; now 11 of 26, with no new pending or skipped file):

- `exceptions/engine-errors.js`: every error the engine itself throws
  (calling or constructing a non-callable, property access on
  null/undefined, unresolvable references, TDZ reads and writes, const
  assignment, strict-mode unresolvable writes, `instanceof` and `in` on
  non-objects), checked by `name` and the whole `instanceof` chain.
- `exceptions/error-objects.js`: the seven native error constructors,
  with and without `new`; `name`, `length`, prototypes; message
  conversion; `Error.prototype.toString` with empty or replaced
  name/message; `cause` (only from an options object that has one); an
  error used as a prototype.
- `exceptions/unwinding.js`: throw/return/break/continue through
  `finally` across frames, rethrow, every override case, labelled
  breaks, a `finally` that cancels a throw or return, `switch` inside
  `try` and the reverse, thrown values of every type, errors from
  callbacks and closures, catch-parameter scope, 1,000 throw/catch
  iterations.
- `exceptions/error-order.js`: which operands are evaluated before an
  operation throws (arguments before the callee check, RHS before the
  failed store, left before right), short-circuiting past a throw, and
  stack overflow as a catchable `RangeError` that leaves the engine
  usable (also through `finally` frames).
- `errors/uncaught-{tdz,after-finally,rethrown,primitive,overflow}.js`:
  scripts that end with an uncaught error, compared by name and phase.

All files avoid features main doesn't have yet (array literals,
destructuring, classes, for-in, `Object.*`, methods on primitives and
`Object.prototype`), so they run today instead of being skipped.

## Harness fix found by the corpus

`errors/uncaught-primitive.js` exposed a mismatch between the two
adapters: `drivers/node-driver.js` names an unnamed thrown value by its
`typeof` (message `String(value)`), while the FerroJS adapter in
`crates/ferrojs-test262/src/engine.rs` reported `(thrown <value>)` with an
empty message, so a thrown primitive could never match in the
differential test. The FerroJS adapter now uses the Node driver's
convention (`unnamed_thrown`), with a unit test
(`ferrojs_reports_thrown_primitives_like_the_node_driver`). A `typeof`
result is never an error type's name, so a thrown primitive still can't
pass a Test262 negative test; the Test262 count is unchanged.

Noticed, not changed: for a thrown *object*, the FerroJS adapter prefers
the `name` property and the Node driver the constructor's name, so
`throw { name: 'X' }` would differ. Corpus files avoid it; aligning the
two is a choice for the Test262 judge and is left for a later run.

Also noticed (by design, D-053, until 1.13a/1.13d): reading an
`Object.prototype` name such as `toString` on a plain object, or any
property of a number primitive, throws `undefined`.

## Gate (2026-12-24, on this branch)

- `cargo fmt --all --check`: pass
- `cargo clippy --all-targets -- -D warnings`: pass
- `cargo test --release`: pass (0 failures)
- Test262: 12313 passing, 0 newly passing, 0 regressions (baseline
  unchanged)
- `jsdiff --engine node tests/diff`: 26 match
- `jsdiff --engine ferrojs tests/diff`: 11 match, 0 differ, 1 pending,
  14 skipped
- `tools/fuzz.sh smoke`: pass
- `tools/bench.sh check --write`: 27 benchmarks, 0 slower than 3%.
  The rewrite only reflected this sandbox's newer rustc (1.100.1 vs the
  baseline's 1.97.0); no engine code changed, so the baseline file was
  left as it is on main.
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no CI Miri needed)
- `tools/deny.sh`: pass

No independent review: nothing in `ferrojs-core`, `unsafe`, the GC or the
JIT changed (AUTOPILOT step 10). No decision number used.
