Status: HELD

# side-bindings-corpus: differential corpus for block scoping and hoisting

Branch `hold/side-bindings-corpus`, side task (no lane owns it). Run of
2026-12-25 07:12 UTC.

## What was built

Two new files in the differential corpus (D-013), both matching Node.js
line for line on the current main engine:

- `tests/diff/functions/block-scope.js` (50 printed lines): per-iteration
  `let` copies in C-style `for` (closures in the body, test, update and
  initializer, mutation through a closure, two bindings per head), `var`
  versus `let` heads, `while` / `do-while` block bindings, `break` /
  `continue`; TDZ (self-reference, early closure call, `typeof`, for-head);
  `const` assignment in plain, compound, update and destructuring form,
  with the right side evaluated first; shadowing at several depths;
  `switch` sharing one scope across cases; `catch` parameter scope,
  destructuring and optional binding; block-scoped classes, their TDZ and
  the class-body const name binding; labeled blocks.
- `tests/diff/functions/hoisting.js` (38 printed lines): function and
  `var` hoisting and redeclaration, var-in-blocks, strict-mode hoisting,
  parameter defaults (order, TDZ between parameters, per-call evaluation,
  outer and self references, `length`), named function expressions
  (read-only name, sloppy and strict), arrow `this` / `arguments`,
  closures sharing and outliving frames, parameter/function and
  parameter/var name clashes, global var/function properties versus
  top-level `let` / `const`, implicit globals and the strict error.

It builds on main as of `origin/main` at branch time; no engine code
changed.

## Gaps found (cases left out because main can't run them yet)

Main reports these as "not supported by FerroJS yet", so they were taken
out rather than listed in `pending.txt`:

- `for-in` and `for-of` (per-iteration bindings, the for-of head TDZ);
  presumably covered once the lane branches land.
- Function declarations in blocks, even in strict code (the engine reports
  them as Annex B). Strict block functions are plain ES2015 block scoping,
  not Annex B, so this is worth a roadmap task.
- Annex B B.3.4 `var` redeclaring a simple catch parameter.
- A parameter redeclared by `var` in the body when a closure in the
  parameter list captures it (separate parameter/body environments,
  FunctionDeclarationInstantiation step 28).

A later run could add these cases back once the features are on main.

## Gate

- `cargo fmt --all --check`: pass
- `cargo clippy --all-targets -- -D warnings`: pass
- `cargo test --release`: pass (448 tests)
- Test262: 36333 passed of 103348 runs, 0 newly passing, 0 regressions
- jsdiff `--engine node`: 66 / 66 match; `--engine ferrojs`: 57 match,
  0 differ, 4 pending, 5 skipped (both new files match)
- `tools/fuzz.sh smoke`: pass
- `tools/bench.sh check --write`: pass, 54 benchmarks, none slower than 3%
  (baseline left unchanged: only sub-0.01% noise, no code changed)
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, ferrojs-core unchanged (allowed by the gate)
- `tools/deny.sh`: pass

No independent review needed: no ferrojs-core, unsafe, GC or JIT code
touched. No decision entry needed.
