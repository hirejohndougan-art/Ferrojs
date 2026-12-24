Status: HELD

# Side: iterator-protocol corpus

Branch `hold/side-iterator-corpus`, based on `origin/main` at 0631f4e
(the merge of the held Phase 1 work, D-135). Tests only: no Rust code
changed, no decision needed.

## What was built

Three differential-corpus files (D-013) for the iterator protocol, which
no corpus file covered before (only one destructuring case used a
custom `return()`):

- `tests/diff/functions/iterator-protocol.js` — runs and **matches Node
  today** (53 printed lines). A traced iterable records every protocol
  step, so the file checks the exact order of `[Symbol.iterator]`, the
  `next` read, `next()` calls (with zero arguments), and the `done` and
  `value` reads. It covers spread into arrays and calls; array
  destructuring that stops early (closes), runs out, uses holes, an empty
  pattern or a rest element (does not close); a throwing default
  initializer and a throwing assignment target (close); target evaluation
  order in assignment patterns; nested patterns; the protocol TypeErrors
  (not iterable, non-object iterator or result, non-callable `next` or
  `@@iterator`, `null`/`undefined`/number); errors from `next()`, `done`
  and `value` (no close); `return()` that throws, returns a primitive, or
  is missing; generators destructured and spread (their `finally` runs);
  a `yield` inside `finally` during `return()`; `yield*` forwarding
  `next`, `return` and `throw`, and an inner iterator with no `throw`
  (closed, then TypeError); array iterators (live length, holes,
  shrinking, `values === @@iterator`, done stays done) and an own
  `@@iterator` on an array.
- `tests/diff/control/iterators.js` — the same protocol through `for-of`:
  completion, `break`, `continue`, labeled `break`/`continue` over nested
  loops (inner closed first), `return` from the body, a throw in the body
  (its error beats one from `return()`), break with a throwing or
  primitive-returning `return()`, member and pattern loop targets, fresh
  `let` bindings per iteration, string and live-array iteration.
  **Skipped today**: FerroJS has no `for-of` statement yet ("not supported
  by FerroJS yet: for-of"). It is not on the Phase 1 roadmap; the file
  starts checking itself the day `for-of` lands, like the held
  `side-enum-order` for-in file.
- `tests/diff/builtins/string-iterator.js` — `String.prototype[@@iterator]`
  and string iterator objects, destructuring a string, spreading a
  `String` object, `yield*` over a string, a generic receiver and a
  `null` receiver. **Listed in `pending.txt`**: string iterators are not
  built (documented at the top of `crates/ferrojs-vm/src/builtins/iterator.rs`);
  spread of a primitive string works only because it is special-cased.

## Findings for the task that builds string iterators and for-of

- Every path to GetIterator of a string other than spread fails with an
  **uncaught `undefined`** (the engine's `fail()` placeholder), and so
  does even reading `String.prototype[Symbol.iterator]` or
  `Symbol.iterator in String.prototype`. Script code can catch it as
  `undefined`, which no real engine throws. Examples:
  `const [a] = 'xy'`, `[...Object('ab')]`, `function* g() { yield* 'ab' }`.
- Function declarations directly inside blocks are not supported yet
  (Annex B), so the corpus files declare block-level helpers with
  `const f = function f() {}`.
- Strings with lone surrogates are not supported yet; the files use
  astral code points instead.

## Gate (all on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --release`: pass.
- Test262: **36,333 passing**, 0 newly passing, 0 regressions (baseline
  unchanged).
- `jsdiff --engine ferrojs tests/diff`: 67 files, 56 match, 0 differ,
  5 pending (one new: `builtins/string-iterator.js`), 6 skipped (one new:
  `control/iterators.js`). `jsdiff --engine node`: 67 of 67 match.
- `tools/fuzz.sh smoke`: pass. `tools/bench.sh check --write`: 54
  benchmarks, none slower (only sub-0.01% noise moved, so the baseline
  is left as on main). `tools/dispatch-flat.sh`: pass.
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged. `tools/deny.sh`:
  pass.
- No independent review: the change has no Rust code, `unsafe`, GC or
  `ferrojs-core` changes (AUTOPILOT.md step 10).
