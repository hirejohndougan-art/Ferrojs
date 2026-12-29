Status: HELD

# side-this-corpus: differential corpus for `this` binding

Branch `hold/side-this-corpus`, side task (no lane owns it). Run of
2026-12-26 17:12 UTC.

## What was built

Three new files in the differential corpus (D-013), no engine changes:

- `tests/diff/functions/this-binding.js` (54 printed lines, matches Node.js
  line for line on main): global `this` in a script; sloppy versus strict
  plain calls; primitive receivers (number, string, boolean, symbol) boxed
  in sloppy code and kept in strict code, null/undefined receivers through
  `call`/`apply`, a fresh wrapper per call; methods added to
  `Number.prototype`/`String.prototype`; method calls, extracted methods,
  `(obj.m)()` versus `(0, obj.m)()` and assignment results, borrowed and
  nested methods; arrows closing over `this` (ignoring call/apply/bind,
  nested arrows, top-level arrows, `this` fixed at creation); `bind`
  fixing `this` once; `new` on a bound function ignoring the bound
  `this`; constructors with object and primitive returns; accessors
  getting the original receiver through the prototype chain; `thisArg`
  of `forEach`/`map` (sloppy, strict, arrow); generators; class
  methods (strict, extracted), static methods, field initializers;
  derived constructors (ReferenceError before `super()`, including from
  an arrow, second `super()` call); `super` property calls keeping the
  current receiver in a borrowed method.
- `tests/diff/functions/this-optional-call.js`: optional calls keep the
  base as `this`. FerroJS skips it until optional chaining is supported.
- `tests/diff/functions/this-fields-super.js`: `this` in arrows in class
  field initializers, `super` in object-literal methods with a
  `__proto__` literal. FerroJS skips it until both are supported.

The two skipped files report `Unsupported`, so they count as skipped, not
pending, and start checking on their own once the features land.

## What it builds on

main at 0631f4e (the merged held Phase 1 work, D-135). No other branch.
No decision entry was needed.

## Gate

All steps pass on the branch: fmt, clippy (`-D warnings`), `cargo test
--release`, Test262, diff (`--engine node`: 67/67 match; `--engine
ferrojs`: 56 match, 0 differ, 4 pending, 7 skipped), fuzz smoke, bench
check (54 benchmarks, none slower than 3%; counts moved by a few
instructions with no code change, so the baseline was left as on main),
dispatch-flat, Miri (skipped: no nightly here and `ferrojs-core` is
unchanged), cargo-deny. No independent review: test files only.

Test262: 36333 passing (0 new, 0 regressions).
