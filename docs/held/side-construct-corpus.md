Status: HELD

# side-construct-corpus — differential corpus for object construction

Branch `hold/side-construct-corpus`, side task (no lane has it). Built on
`main` at 0631f4e. Only new files under `tests/diff/construct/` and one
line in `tests/diff/pending.txt`; no engine code changed, so no decision
entry was needed (none of D-125..D-139 used).

## What was built

How `new` works was covered by a single `new.target` line in the corpus.
Four new files:

- `construct/new-target.js` — `new.target` in plain functions (call vs
  `new`), methods, inner functions, base/implicit/explicit derived
  classes (prototype taken from `new.target`), the abstract-class and
  call-or-construct patterns, bound functions (once and twice, and a bound
  class), field initializers, static blocks and methods, generators and
  async functions.
- `construct/return-override.js` — what a constructor returns (§10.2.2
  [[Construct]]): base functions and classes drop primitives (number,
  string, null, symbol, boolean) and keep objects, functions, arrays and
  wrappers; derived classes accept an object (with or without super()),
  accept undefined only after super(), throw TypeError on primitives and
  ReferenceError on an uninitialized `this`; fields are put on the object
  a base returned; `finally` runs before the result is checked.
- `construct/constructors.js` — IsConstructor: arrows, async arrows,
  methods, getters, class and static methods, generators, async
  functions, built-in methods, `Symbol`, primitives and bound arrows throw
  TypeError; classes called without `new` throw; Error/Number/String/
  Boolean/Object/Array with and without `new`; `new` precedence
  (`new a.b()`, `new X().m()`, `new X`, `new (f())()`, `new f()` returning
  a function, `new new F()()`); evaluation order (callee, arguments, then
  the constructor check); spread arguments; `prototype` read at
  construction time, with the Object.prototype fallback for non-object
  and null prototypes; `this` before super(), super() twice (second call's
  side effects and argument evaluation happen before the throw), `this` in
  an arrow before super(); `extends null`; super() following the
  constructor's [[Prototype]] after `Object.setPrototypeOf`; subclasses of
  TypeError, Array and Object.
- `construct/pending-arrows.js` — `new.target` and super() inside arrow
  functions (in functions, field initializers, derived constructors,
  nested arrows, super() twice from an arrow). The compiler rejects these
  today ("`new.target` in arrows", "super calls"), so the run skips the
  file; it is listed in `pending.txt` like `classes/pending-arrows.js`
  until the compiler accepts those forms. Not on the roadmap yet.

FerroJS matches Node on the first three files. No engine bugs turned up
beyond the two unsupported arrow forms above. Reflect, the `Function`
constructor and async generators aren't in the engine yet, so the corpus
avoids them.

## Gate (2026-12-29, this branch)

- `cargo fmt --check`, `clippy -D warnings`, `cargo test --release`: pass
- Test262: **36333 passing**, 0 newly passing, 0 regressions (baseline
  unchanged)
- jsdiff node vs node: 68/68 match; ferrojs vs node: 58 match, 0 differ,
  4 pending (unchanged list), 6 skipped (includes the new pending-arrows)
- fuzz smoke, bench check (54 benchmarks, none slower; count noise of a
  few instructions not committed since no code changed), dispatch-flat,
  deny: pass
- Miri: skipped locally (no nightly); `ferrojs-core` unchanged, so the
  step passes. No independent review needed (AUTOPILOT step 10: no core,
  unsafe, GC or JIT change).
