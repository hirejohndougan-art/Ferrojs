Status: HELD

# Side task: strict-mode and hoisting corpus; strict block functions

Branch `hold/side-strict-corpus`, built on `origin/main` at 0631f4e by the
scheduled autopilot run of 2026-12-25 05:12 UTC, under John's merge hold;
not merged, no pull request.

## Why

No lane task was stopped: all 17 lane branches are HELD (1.12d's newest
commit says "lane stopped" but its held file is HELD). So this run took a
side task. The differential corpus had no file for strict mode or for
hoisting and the TDZ, and none of the unmerged side branches
(builtins-bench, call-speed, enum-order, iterator-corpus,
templates-corpus) covers them.

## What was built

- `tests/diff/functions/strict-mode.js`: writes that fail silently in
  sloppy code and throw in strict code (undeclared names, read-only and
  inherited read-only properties, getter-only accessors, non-extensible
  objects, `delete` of non-configurable properties, properties on
  primitives); `this` in plain calls (boxing, `null`/`undefined`);
  directive prologues (a later `"use strict"` is not a directive, one after
  another directive is); strictness inherited by nested functions, arrows
  and class bodies; unmapped `arguments`. Matched Node at once.
- `tests/diff/functions/hoisting.js`: `var` and function hoisting,
  duplicate declarations, parameter/`var`/function name clashes, the TDZ of
  `let`/`const`/`class` (including closures created before the
  declaration and shadowing), per-iteration bindings, default-parameter
  scope, named function expressions (read-only name, TypeError in strict
  code), global declarations on `globalThis`, and strict block functions.
- The corpus found a gap: a function declared in a block was rejected as
  "function declarations in blocks (Annex B)" even in strict code, where
  it is an ordinary lexical binding of the block
  (BlockDeclarationInstantiation, ECMA-262 §14.2.3 step 3.b). In
  `ferrojs-compiler/src/codegen.rs`, `block` and `switch` now create the
  closures of a strict block's (or case block's) function declarations when
  the block is entered, through a new `hoist_functions_in(stmts, from)`
  that locates the bindings from the block's own scope (locating them from
  the function's scope failed for a block function that captures itself,
  such as a recursive one). Sloppy code still reports Annex B §B.3.2 as
  unsupported; the existing "stays unsupported" test for it is unchanged.
- Eight Node-checked script cases in
  `ferrojs-compiler/tests/common/script_cases.rs` (run on the compiler's
  toy interpreter and on the real VM, with and without GC stress): use
  before the declaration line, `typeof` outside the block, shadowing an
  outer function, recursion, per-iteration capture in a `for (let ...)`
  body, switch cases (call from an earlier case, `typeof` in `default`),
  and a block function capturing a block `let`.
- `for-in`, `for-of`, and a body `var` redeclaring a parameter that a
  parameter closure uses are not supported on `main` yet, so the corpus
  avoids them rather than listing the files as pending.

## What it builds on

`origin/main` at 0631f4e (the merged Phase 1 work, D-135). Touches only
`codegen.rs`'s `block`, `switch` and `hoist_functions`, the script cases
file, two new corpus files and the two baselines. `ferrojs-core` is
unchanged.

## Gate

All steps passed on the branch:

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`:
  clean.
- `cargo test --release`: all suites pass.
- Test262: **36,355 passing** (36,333 before: +22, 0 regressions), written
  to the baseline. The new passes are strict block and switch function
  declarations (`language/function-code/*-onlystrict`,
  `language/global-code/*-strict`, `language/block-scope/...`,
  `statements/switch/scope-lex-*`, `statements/break/S12.8_A3/A4`,
  `staging/sm/lexical-environment/block-scoped-functions-strict.js`).
- Differential: node vs node 66/66 match; ferrojs 57 match, 0 differ,
  4 pending, 5 skipped (both new files match).
- `tools/fuzz.sh smoke`: no crashes.
- `tools/bench.sh check --write`: 54 benchmarks, none slower than 3%
  (counts rewritten; all moves under 0.1%).
- `tools/dispatch-flat.sh`: pass.
- `tools/miri.sh`: skipped by rule (no nightly here; `ferrojs-core`
  unchanged against `origin/main`).
- `tools/deny.sh`: advisories, bans, licenses, sources ok.

No independent review: the change is in `ferrojs-compiler`, not
`ferrojs-core`, `unsafe`, the GC or the JIT, and the task is not marked
risky (AUTOPILOT.md step 10).

## Decisions

None. Strict block functions follow the spec; no design choice was made.
