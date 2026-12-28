Status: HELD

# Side task: differential corpus for the `delete` operator (`hold/side-delete-corpus`)

Run of 2026-12-28 09:12 UTC (scheduled autopilot, merge hold). Every lane
task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD and none had
stopped, so this run took a side task (step 3b): more tests for code on
`main`. The existing corpus only checked `delete` on plain configurable
properties (`operators/unary-relational.js`, `basics/unary-misc.js`).

**What was built.** Test files only; no engine code changed.

- `tests/diff/operators/delete.js` (matches Node): §13.5.1 and
  [[Delete]] on non-configurable properties (false in sloppy code,
  TypeError in strict code, the property stays), configurable
  non-writable ones, frozen, sealed and non-extensible objects, accessors
  (removed without calling the getter or setter), shadowed and inherited
  properties, arrays (holes, `length` kept, `length` itself refused,
  frozen arrays, sparse and named keys), string primitives and `String`
  wrappers (indices and `length` refused, missing indices and inherited
  methods true), null and undefined bases, the evaluation order
  (object, key expression, then ToPropertyKey; with a null base the key
  expression runs and the TypeError comes before ToPropertyKey), mapped
  and strict `arguments` (a deleted element stops tracking its
  parameter; strict `callee` refuses), `Math.PI`, `NaN` and `undefined`
  on the global object, function `length`, `name` and `prototype`, class
  `prototype`, symbol and numeric-like keys, `-0` as a key, and key order
  after delete and re-add.
- `tests/diff/operators/pending-delete.js`: the cases FerroJS can't
  compile yet. jsdiff counts it as skipped, and it starts checking by
  itself once they land: `delete` on optional chains (optional chaining
  is unsupported on `main`), on bindings (var, function, parameter,
  lexical, implicit and `globalThis` properties, `this`, literals),
  `delete super.x` / `super[k]` (ReferenceError after the key is
  evaluated), deletion of a not-yet-visited key during `for-in`, and a
  deleted `Array.prototype` method reading as `undefined`.
- `tests/diff/errors/syntax-strict-delete.js` (matches Node): `delete`
  on a parenthesized identifier in strict code is an early SyntaxError.

**Found on the way (not a bug to fix now).** After
`delete Array.prototype.includes`, reading `[].includes` fails as "not
supported" (uncatchable) instead of giving `undefined`. This is the
1.13a guard in `crates/ferrojs-vm/src/builtins/unfinished.rs`: its
`ARRAY` list still names every `Array.prototype` method, and it is still
needed for the ones missing on `main` (`copyWithin`, `flat`, `flatMap`
and a few more). When the last of those lands, the list should shrink to
what is still missing, or go; `pending-delete.js`'s last case then
checks it.

**Builds on.** `main` at 0631f4e (Phase 1 merged, D-135).

**Decisions.** None (test files only).

**Gate** (on this branch, 2026-12-28): fmt, clippy `-D warnings`,
`cargo test --release` (0 failures), Test262, jsdiff `--engine node`
(67/67 match) and `--engine ferrojs` (57 match, 0 differ, 4 pending, 6
skipped: the new `pending-delete.js` among the skipped), fuzz smoke,
bench check (54 benchmarks, none slower than 3%; the rewritten baseline
held only this machine's Valgrind noise of a few instructions, so it was
left as on `main`), dispatch-flat, Miri (skipped: no nightly here;
`ferrojs-core` unchanged against `origin/main`), cargo-deny. No
independent review needed: no `ferrojs-core`, `unsafe`, GC or JIT code.

**Test262:** 36333 passing (0 newly passing, 0 regressions).
