Status: HELD

# Side task: operators differential corpus

Branch `hold/side-operators-corpus`, based on `origin/main` at 073fc6a
(CI concurrency fix, after 1.17). Tests only: no engine code changed.

## What was built

Six new files under `tests/diff/operators/` (D-013 corpus), each checked
against Node 22:

- `bitwise.js`: `& | ^ ~ << >> >>>` with ToInt32/ToUint32 wrapping
  (2^31, 2^32, 1e20, fractions, -0, NaN, Infinity), shift counts masked
  to five bits (32, 33, -1), string/bool/null/undefined operands,
  compound forms, precedence, and a loop-built bitmask with popcount.
- `assignment.js`: `+= -= *= /= %= **=`, string `+=`, assignment as an
  expression and chained, a computed target evaluated once
  (`target()[key()] += 1`, `box[idx++] += 10`), `||= &&= ??=` on
  properties, locals and accessors (no setter call when they
  short-circuit), captured variables, ReferenceError on undeclared
  compound targets.
- `logical.js`: `&& || ??` return values and short-circuiting (call
  logs), mixing with parentheses, nested `?:`, the comma operator
  including in `for` headers, `!`/`!!` on every primitive kind.
- `unary-relational.js`: `typeof` (including undeclared names),
  `delete` (own, missing, computed, numeric keys, non-references),
  `void`, `in` (own, inherited, numeric keys, TypeError on a
  primitive), `instanceof` (prototype chains built with constructors,
  primitives, TypeError on a non-callable), prefix/postfix `++`/`--`
  on locals, strings, null, undefined and properties (postfix returns
  the ToNumber'd old value), unary `+`/`-` and -0, `**` (right
  associative, NaN cases), relational comparisons on numbers, strings,
  mixed types, NaN, booleans and infinities, `==`/`===`/`!=`/`!==`.
- `accessors.js`: object-literal getters and setters: `this`,
  inheritance through a constructor's prototype, setter on the
  prototype writing to the receiver, getter-only assignment ignored in
  sloppy code, setter-only reads, computed accessor keys, stateful and
  throwing getters.
- `optional-chaining.js`: `?.`, `?.[]`, `?.()`, whole-chain short
  circuit (argument not evaluated), base evaluated once, `this` kept,
  TypeError from a later plain access. FerroJS reports optional
  chaining as unsupported, so jsdiff counts it as skipped; it starts
  being checked automatically once the compiler supports it. No
  roadmap task covers optional chaining yet; a future planning run
  may want to add one.

Corpus result: 23 files, 7 match (5 new), 0 differ, 1 pending
(existing `basics/arithmetic.js`), 15 skipped. Node-vs-Node self-check:
23/23 match.

## Left out on purpose (known gaps owned by lanes)

These were tried and removed so the files run on today's `main` and do
not trip `pending.txt` when the lane work is combined:

- array literals (1.12b), `for-in`, BigInt literals;
- `Object.create`, `Object.keys`, `hasOwnProperty`, `Function` (1.13a);
- ToPrimitive through `valueOf` on plain objects (1.13d): today
  `({ valueOf() { return 9 } }) & 12` ends in `Uncaught undefined`;
- method calls on primitives, e.g. `'ab'.toUpperCase()` (1.13d ToObject,
  1.13e): today they throw the value `undefined` instead of working
  (and the thrown value is not a TypeError).

Once those land, the files can be extended with array, `valueOf` and
wrapper cases.

## Gate (run on this branch, 2026-12-23)

- `cargo fmt --all --check`: ok
- `cargo clippy --all-targets -- -D warnings`: ok
- `cargo test --release`: ok (41 suites, 0 failures)
- Test262: 12313 passing, 0 newly passing, 0 regressions (baseline
  unchanged)
- jsdiff `--engine node`: 23/23 match; `--engine ferrojs`: 7 match,
  0 differ, 1 pending, 15 skipped
- `tools/fuzz.sh smoke`: ok
- `tools/bench.sh check --write`: 27 benchmarks, 0 slower than 3%
  (counts identical or within 0.05%; baseline file not rewritten since
  no code changed)
- `tools/dispatch-flat.sh`: ok
- `tools/miri.sh`: skipped (no nightly; `ferrojs-core` unchanged)
- `tools/deny.sh`: advisories, bans, licenses, sources ok

No independent review: the change is test files only (AUTOPILOT step
10 does not apply). No decision entry needed.
