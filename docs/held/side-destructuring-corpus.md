Status: HELD

# Side task: destructuring differential corpus (`hold/side-destructuring-corpus`)

Branch `hold/side-destructuring-corpus`, based on `origin/main` at 0631f4e
(the merge of the held Phase 1 work, D-135). Tests only: no Rust code
changed, no decision needed. Run 2026-12-26 (all 17 lane tasks were already
HELD, so this run took a side task).

## What was built

Six differential-corpus files (D-013) in a new `tests/diff/destructuring/`
directory. Before this, destructuring (task 1.12c) had a single 55-line
corpus file. Every expected line comes from Node 22 and was checked by hand
against the spec algorithms named in each file.

- `order.js` (**matches**): order of computed keys, property reads (through
  getters), defaults and stores in binding and assignment patterns; defaults
  only for `undefined`, never for `null`, `0`, `''` or `false`; target
  reference before the read (KeyedDestructuringAssignmentEvaluation) and
  before the iterator step (IteratorDestructuringAssignmentEvaluation);
  initializer first; defaults that use earlier bindings; an assignment
  expression's value is its right-hand side; ToPropertyKey once per key.
- `iterator-close.js` (**matches**): when IteratorClose runs: short
  patterns, exact length, elisions (including a trailing one), the empty
  pattern, rest (no close), a throwing default (closes only if not done),
  a throwing `next` (no close), a throwing setter target (its error beats
  one from `return`), `return` that throws or returns a primitive on normal
  completion (TypeError) and on throw completion (ignored), no `return`
  method, generators' `finally`, nested patterns closing inner before outer.
- `errors-and-rest.js` (**matches**): RequireObjectCoercible for `null`,
  `undefined` and empty patterns; primitives read through wrappers; the
  GetIterator TypeErrors; nested `null` reached in order; object rest
  (CopyDataProperties): own enumerable string and symbol keys only, getters
  read once, plain data properties on an ordinary object, excluded keys via
  ToPropertyKey, rest of strings, numbers, arrays and `null`, key order,
  member-expression rest targets; array rest, holes and defaults; partial
  assignment before an error.
- `contexts.js` (**matches**): parameters (patterns, defaults using earlier
  parameters, `length`), arrows, methods and setters, catch parameters
  (including `null`), `var` hoisting and let/const TDZ in defaults, swaps,
  repeated and member targets, function names from pattern defaults, odd
  keys, destructured `yield` results.
- `loops.js` (**skipped**: for-of and for-in are not built on main yet):
  declaration and assignment patterns in for-of/for-in heads, fresh
  bindings per iteration, element iterators closed, the outer iterator
  closed when the pattern throws. It runs as soon as the loops land.
- `strings.js` (**pending**, new `tests/diff/pending.txt` line): array
  patterns over strings (code points, lone surrogates, wrappers, catch and
  parameter patterns). `String.prototype[@@iterator]` is deliberately
  unfinished on main (`builtins/unfinished.rs` makes it fail cleanly), as
  the iterator corpus also found; take the line off when string iterators
  land.

The FerroJS run found no engine bug in the parts it can run: all four
runnable files match Node.

## Gate result (on this branch)

- `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --release`: pass
- Test262: **36,333 passing**, 0 newly passing, 0 regressions
- `jsdiff --engine node`: 70 files, 70 match
- `jsdiff --engine ferrojs`: 70 files, 59 match, 0 differ, 5 pending, 6 skipped
- `tools/fuzz.sh smoke`: pass
- `tools/bench.sh check --write`: 54 benchmarks, none slower than 3%
  (counts moved only by noise; the baseline is left unchanged since no
  Rust code changed)
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no CI Miri needed)
- `tools/deny.sh`: advisories, bans, licenses, sources ok

No independent review: AUTOPILOT step 10 does not apply (no
`ferrojs-core`, `unsafe`, GC or JIT change).

## Merging

Touches only `tests/diff/destructuring/` (new), `tests/diff/pending.txt`
(one appended line; may conflict textually with other branches that append
there, such as `hold/side-iterator-corpus`, and both lines should be kept)
and this file.
