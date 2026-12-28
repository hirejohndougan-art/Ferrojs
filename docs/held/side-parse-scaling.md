Status: HELD

# Side task: the compiler scales linearly with script size (`hold/side-parse-scaling`)

Run of 2026-12-28 21:12 UTC (scheduled autopilot, merge hold). Every lane
task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD and no lane branch
had stopped, so this run took a side task (prompt step 3b). No scaling
benchmark measured the front end or the bytecode compiler, so this run
probed both with large generated scripts, found three paths that grow
with the square of the input, and fixed them. No decision entry: D-125 to
D-139 are all used on `hold/` branches, and nothing here is hard to
change (the fixes are internal to `codegen.rs` and keep its output).

Based on `origin/main` at 0631f4e (the recorded merge of the held Phase 1
work, D-135).

## What was built

- **`Gen::claim_locals`** (`crates/ferrojs-compiler/src/codegen.rs`)
  walked every symbol of the whole program for each function it
  compiled, to find the function's own locals. `Analysis::new` now groups
  the symbols by owning function scope once (`Analysis::owned`, in symbol
  order, so registers are assigned exactly as before).
- **`Gen::new`** scanned every environment scope of the program per
  function to set `uses_envs`. `Analysis::env_owners` holds their owning
  function scopes, computed once.
- **`has_side_effects`** walked an operand's whole subtree, and the
  compiler asks it at each level of a nested expression, so
  `a + (1 + (2 + ...))` was quadratic in its depth. It now looks at no
  more than 64 nodes (`SIDE_EFFECT_BUDGET`) and answers "may assign" past
  that. Every caller (binary operators, `op=`, computed member keys and
  member assignment) treats `true` as "copy the left operand to a
  temporary first", so the only change is an extra register move for an
  operand with more than 64 nodes.
- Measured natively before and after (whole compile, release build):
  8,000 top-level functions 7.8 s → 0.12 s; an expression nested 8,000
  deep 0.43 s → 0.02 s.
- **Benchmarks** (`crates/ferrojs-bench/benches/parse.rs`): ten new
  `_n`/`_2n` scaling pairs, checked by `benchcheck` (limit 2.2×, D-066):
  `parse_only.{functions,nested}` and
  `compile.{functions,statements,nested,literals}`. All are 1.97–2.00×
  now; `compile.functions` was 2.37× after the first fix alone, which is
  how the `uses_envs` scan was found.
- **Tests** (`crates/ferrojs/tests/large_scripts.rs`): assignments to the
  left operand's local inside a nested right operand (for `+`, `+=`, a
  computed key, `||` and a template literal) at depths inside, at the
  edge of and far past the budget, with and without GC stress, against
  Node.js's results; a 2,000-deep pure expression; 3,000 functions, each
  with a parameter, locals and a closure.

## Found, not fixed (needs a decision)

- Source nested about 4,000 levels deep (blocks such as `{ { { ... } } }`)
  overflows the native stack inside `ferrojs_compiler::parse` (oxc's
  recursive descent and semantic pass) and aborts the process on the main
  thread's 8 MiB stack; 2,000 levels are fine. Any embedder that runs
  untrusted source is exposed. Options for a later run: a nesting-depth
  pre-scan that reports a `SyntaxError`/`RangeError`, or parsing on a
  thread with a large stack (as the Test262 runner could). Either needs a
  decision entry, and none was free in this run's range.

## Gate (all on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --release`: pass.
- Test262: **36333** passing, 0 newly passing, 0 regressions.
- `ferrojs-diff`: node vs node 64/64 match; ferrojs 55 match, 0 differ,
  4 pending, 5 skipped (unchanged).
- `tools/fuzz.sh smoke`: pass.
- `tools/bench.sh check --write`: 66 benchmarks, 0 slower than 3%,
  0 missing; every scaling pair linear. Baseline written with the twenty
  new benchmarks.
- `tools/dispatch-flat.sh`: pass. `tools/miri.sh`: skipped,
  `ferrojs-core` unchanged. `tools/deny.sh`: pass.
- Independent review: not required (step 10: no `ferrojs-core`, `unsafe`,
  GC or JIT change). The three changes were checked by hand: the first
  two compute the same sets as before; the third only answers `true`
  more often, which every caller handles by copying.
