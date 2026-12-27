Status: HELD

# side-class-corpus: differential corpus for classes

Branch `hold/side-class-corpus`. Corpus files only, no engine code. New
directory `tests/diff/classes/`:

- `members.js` (matches Node): attributes of methods, accessors, static
  members, fields, `prototype`, `constructor`, `name` and `length`; own
  property order on the prototype and the constructor; `Object.keys` and
  JSON of instances; methods and accessors have no `prototype` and refuse
  `new`; getter-only writes throw in class code; non-writable
  `prototype` (sloppy and strict); class bodies are strict; accessor
  halves joined across other members; a method replacing an accessor and
  the reverse; numeric, hex, float and string-literal member names;
  `static name`/`static length` overrides.
- `heritage.js` (matches Node): extending plain constructor functions
  (statics inherited, `super.method`), evaluation order of heritage vs
  computed keys vs static initializers, rejected heritages (number,
  object, arrow, method, generator, non-object `prototype`, `undefined`),
  `extends` with a `null` prototype, `prototype` read exactly once (getter
  on a bound function), default derived constructors forwarding all
  arguments without using `Array.prototype[Symbol.iterator]`, extending
  `Error`/`TypeError`, `extends null` statics and methods, static `super`
  through three levels, `super()` after `Object.setPrototypeOf` on the
  class, `super.method` resolved through the HomeObject.
- `methods.js` (matches Node): generator and static generator methods,
  `Symbol.iterator` and `Symbol.toStringTag` members, arrows created in
  constructors and methods capturing `this`, `super()` ordering, async
  methods (static and instance), classes created per loop iteration and in
  factories, shared methods vs per-instance fields, field order, accessor
  override of one half, chaining, recursion through the class name and
  `this.constructor`.
- `scoping.js` (matches Node): block scoping and TDZ of declarations,
  `typeof` in the TDZ, shadowing, inner immutable name of class
  expressions, mutable outer binding, classes in `switch` cases, closures
  kept by instances, self-referencing heritage and computed keys in the
  TDZ, static initializers seeing the binding.
- `pending-arrows.js` (listed in `pending.txt`; FerroJS skips it): arrows
  in class field initializers ("`this` in an arrow in a class field
  initializer") and `super` inside arrows ("super outside class methods",
  "super calls") in fields, static fields, nested in methods and in
  derived constructors.

Gaps found while writing, not covered by any roadmap task: the two
arrow gaps above (compiler refusals; a future task could capture the
home object, `this` and `new.target` for arrows); `for-of` and `for-in`
statements are still refused by the compiler on `main`; the `Function`
global is not defined; script-defined `Symbol.hasInstance` (already
noted by side-literals-corpus, which holds `objects/has-instance.js`).

Builds on: `main` at 0631f4e. No decision needed (D-125 to D-139 are all
used by other hold/ branches).

Gate on the branch (2026-12-27): fmt, clippy, `cargo test --release`
all pass; Test262 36333 passing, 0 newly passing, 0 regressions;
differential node-vs-node 68/68 match; ferrojs 58 match, 0 differ,
4 pending, 6 skipped; fuzz smoke 16 targets clean; benchmarks 54, none
slower than 3% (baseline left unchanged: no code changed, only noise);
dispatch-flat ok; Miri skipped (no nightly here; `ferrojs-core`
unchanged); cargo-deny ok. No independent review: no `ferrojs-core`,
`unsafe`, GC or JIT change.
