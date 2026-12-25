Status: HELD

# side-literals-corpus: differential corpus for object literals and `instanceof`

Branch `hold/side-literals-corpus`. Corpus files only, no engine code:

- `tests/diff/objects/literals.js` (matches Node): computed keys (order of
  evaluation, ToPropertyKey through `toString` and `@@toPrimitive`),
  numeric key canonicalization, integer-key ordering (including 2^32-2 and
  2^32-1), duplicate keys, data/accessor replacement, getters and setters
  joined, getter-only writes in sloppy and strict code, attributes of
  literal properties, methods vs functions vs arrows vs generators
  (`prototype`, `new`), function names from literal keys and `length`,
  shorthand, `this` in methods, arrows and getters, reserved-word keys.
- `tests/diff/objects/instanceof.js` (matches Node): OrdinaryHasInstance
  over prototype chains, primitives, null-prototype objects, prototype
  changes after construction, TypeErrors for a non-callable right side, an
  arrow, a non-object `prototype`; bound functions (also bound twice);
  classes; an own `Symbol.hasInstance` of `undefined`/`null`; evaluation
  order; a 50-deep chain.
- Three files for gaps found while writing them:
  - `objects/literal-proto.js`: `__proto__: v` in literals (B.3.1), the
    quoted, shorthand, computed and method forms, `super` in literal
    methods. Skipped: codegen refuses `__proto__` in literals.
  - `objects/literal-spread.js`: `{ ...x }` (CopyDataProperties). Skipped:
    codegen refuses spread in object literals.
  - `objects/literal-names.js`: function names under computed keys.
    Differs (codegen leaves them ""); listed in `pending.txt`.
  - `objects/has-instance.js`: script-defined `Symbol.hasInstance`.
    Differs (`rt_instance_of` refuses the call); listed in `pending.txt`.

Other gaps seen, not in any file: the `Function` global is not defined;
reading `Function.prototype[Symbol.hasInstance]` or
`Object.getOwnPropertyNames(Function.prototype)` hits the "unfinished"
refusal; BigInt literal keys (`{ 1n: x }`) are refused. No roadmap task
covers these four object-literal gaps yet; a future run could add them
(literal `__proto__` and spread are small codegen + one runtime op each).

Builds on: `main` at 0631f4e. No decision needed (D-125 to D-139 are all
used by hold/ branches).

Gate (2026-12-25, on this branch): fmt, clippy, `cargo test --release`
(64 suites, all ok), Test262 36333 passing (0 new, 0 regressions; baseline
unchanged), diff `--engine node` 70/70 match, diff `--engine ferrojs` 57
match / 0 differ / 6 pending / 7 skipped, fuzz smoke ok, bench check ok
(54 benchmarks, none >3% slower; the rewritten baseline held only
noise-level counts, no code changed, so it was not committed to avoid
conflicts with other branches), dispatch-flat ok, miri skipped
(`ferrojs-core` unchanged), deny ok. No independent review needed (no
`ferrojs-core`, `unsafe`, GC or JIT change).
