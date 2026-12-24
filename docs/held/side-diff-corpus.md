Status: HELD

# Side task: differential corpus files that run on main

Branch `hold/side-diff-corpus`, built on `origin/main` at 073fc6a by the
scheduled autopilot run of 2026-12-24 01:12 UTC, under John's merge hold.
Not merged, no pull request.

Why this task: no lane task was stopped (1.12c is STUCK on John's
question; 1.12f and 1.12g wait on it; every other lane task is HELD), so
the run took a side task (prompt step 3b). On `main`, 14 of the 17
`tests/diff/` files are skipped because they use array literals (task
1.12b), so the differential test checked only 2 files against Node.

## What was built

Six new corpus files, written without array literals, `for-in`, arrow
`this`, block-level function declarations, lone surrogates or built-ins
that later lanes add (`Object`, `Number`, wrappers), so FerroJS runs them
today:

- `basics/equality.js`: `==`, `===`, `!=`, `!==` over a 19-value table of
  primitives (signed zeros, NaN, infinities, numeric and odd strings), a
  symmetry/negation check, `<`, `<=`, `>`, `>=` for every pair, string
  order by code unit, object and function identity.
- `basics/unary-misc.js`: `typeof` (including unresolvable names and the
  TDZ), `delete`, `void`, `in` (own, inherited through a constructor's
  prototype, numeric keys, TypeError on a primitive), the comma operator,
  unary `+ - ! ~` over 18 inputs, `++`/`--` on strings, null, undefined,
  booleans and properties.
- `basics/number-format.js`: Number::toString through `String`, templates
  and concatenation for 48 numbers (exponent switch at 1e21 and 1e-7,
  subnormals, 2^53 edges, MAX_VALUE), `%` with signs and infinities, and
  a string round trip.
- `control/labels-finally.js`: labeled blocks and loops, `break` /
  `continue` through one and two `finally` blocks, `return`/`break`/
  `continue` in `finally` overriding a return or a throw, a throw from
  `finally` replacing the first, labeled `while`/`do-while`.
- `functions/recursion.js`: fib, mutual recursion, Ackermann, 3,000-deep
  recursion, named function expressions (read-only name), closure
  counters, recursive closures over `let` loop variables, `this` in
  methods and strict detached calls, unwinding through 200 frames,
  catch-and-rethrow at each level.
- `objects/prototype-chain.js`: constructor prototype chains, shadowing
  and delete, a setter and a getter-only accessor on a prototype (sloppy
  and strict writes), `new` with object/primitive returns, `new` on an
  arrow and a method (TypeError), a 50-deep chain, an object with 300
  named and 50 indexed properties and deletions.

All six match Node. No engine bug was found, so no engine code changed.
The differential run on main now compares 8 files instead of 2.

## What it builds on

The interpreter, objects and accessors already on `main` (tasks through
1.17) and the `ferrojs-diff` harness (D-013, D-065). New files only, in
`tests/diff/`; the only names other hold branches add there are different
(checked against every `hold/` branch), so combining has no conflicts.
When 1.12b lands, these files can keep their object-table style or move
to arrays; either way they keep running.

## Gate

All steps pass on this branch: `cargo fmt --check`, clippy with
`-D warnings`, `cargo test --release`, Test262, the differential runs
(node: 23 of 23 match; ferrojs: 8 match, 1 pending as before, 14
skipped), fuzz smoke (all five targets on main), bench check (27
benchmarks, none slower than 3%; only noise moved, so the baseline was
not rewritten), dispatch-flat (all within 0.06%), Miri (skipped: no
nightly here, and `ferrojs-core` is unchanged against `origin/main`), and
cargo-deny. No independent review: test files only, outside
`ferrojs-core`, `unsafe`, the GC and the JIT (AUTOPILOT.md step 10). No
decision entry was needed.

Test262: 12313 passing (no change, no regressions).
