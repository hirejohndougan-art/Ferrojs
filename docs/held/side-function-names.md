Status: HELD

# Side task: function names from assignments and parameter defaults (D-128)

Branch `hold/side-function-names`, built on `origin/main` at 073fc6a
(after task 1.17). Merge hold: not merged, no pull request.

## What was built
- `ferrojs-compiler` (`codegen.rs`): NamedEvaluation for identifier
  assignment (`x = function () {}`, `x &&= …`, `x ||= …`, `x ??= …`)
  and for a simple parameter's default (`function f(g = () => {})`).
  A parenthesized target (`(x) = …`) stays unnamed (IsIdentifierRef).
  Reuses `property_value`, which object literal keys already used.
- Not covered here on purpose: variable declarations (task 1.12e,
  `hold/1.12e`, does them), destructuring defaults (1.12c), computed
  object keys (need run-time SetFunctionName; noted in D-128).
- Tests: `crates/ferrojs/tests/function_names.rs` (with and without GC
  stress); differential corpus `tests/diff/functions/function-names.js`
  (fails on main, matches Node here), plus four corpus files covering
  what main already supports, all matching Node: `basics/operators.js`,
  `basics/eval-order.js`, `functions/scope.js`, `objects/constructors.js`.

## Combining notes
- `codegen.rs` hunks sit in `init_params` and `assignment`; 1.12c also
  edits both (signature of `init_params`, pattern targets), 1.12e edits
  `declaration` next to `assign_local`. Expect small textual conflicts.
- `function-names.js` avoids declaration naming so it matches with or
  without 1.12e.

## Gate (2026-12-23, this branch)
- fmt, clippy `-D warnings`, `cargo test --release`: pass.
- Test262: 12327 passing (12313 before, +14 newly passing: the
  logical-assignment `namedevaluation` tests and one SpiderMonkey
  staging test), 0 regressions; baseline updated.
- Diff: node self-check pass; ferrojs 7 match, 0 differ, 1 pending
  (existing), 14 skipped.
- Fuzz smoke, bench check (27 benchmarks, none slower than 3%; baseline
  rewritten with the new counts, all within ±0.05%), dispatch-flat,
  deny: pass. Miri: `ferrojs-core` unchanged (skipped by the script).
- Independent review (Critic, Opus 5.5): no serious findings; nits
  only (an extra temporary for named closures into register locals,
  predating this change).
