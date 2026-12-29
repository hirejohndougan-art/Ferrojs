Status: HELD

# Side task: `gen_features` fuzz target (generated Phase 1 scripts)

Branch `hold/side-gen-features`, based on `origin/main` at 0631f4e (the
recorded merge of the held Phase 1 work, D-135). Built by a scheduled
autopilot run on 2026-12-28 under John's merge hold; not merged. Every
lane task (1.12b–1.15) was already HELD, so this run took a side task
(prompt step 3b). No decision entry: D-125 to D-139 are all used on
`hold/` branches, and nothing here needs one (the compiler fix stays
inside D-036 and the class design of 1.12e).

## What was built

- **`fuzz/fuzz_targets/gen_features.rs`**, a grammar-based libFuzzer
  target for what Phase 1 added. `gen_script` (side task, 2026-12-23)
  generates only the pre-Phase-1 language; this one generates strict-mode
  scripts using array literals with holes and spread, the `Array`,
  `String`, `Object`, `Math`, `JSON` and `Symbol` built-ins,
  `call`/`apply`/`bind`, rest and default parameters, `arguments`, array
  and object destructuring (defaults, nesting, rest), template literals,
  classes (fields, methods, accessors, statics, computed symbol keys,
  class expressions, `extends`/`super`), generators (`yield`, `yield*`,
  spread, `next`/`return`/`throw`, `finally` on early exit), the iterator
  protocol by hand, labelled loops, `switch`, symbol keys, async
  functions with `await`, and promise reactions. As in `gen_script`, each
  script runs on a large heap, a small heap and under GC stress, and the
  printed lines and outcome must match. A panic, verifier failure or
  rejected bytecode fails at once.
- What `main` can't compile or run yet is left out, so scripts don't end
  as `Unsupported` or as the clean "unfinished" throw: `for-of`, `for-in`,
  optional chaining, tagged templates, object spread, function
  declarations in blocks, private members, accessors on array-index keys
  (D-071), and the unfinished built-ins `flat`, `copyWithin`, `replace`,
  `localeCompare`, `normalize`, the global `Function` and
  `String.prototype[@@iterator]`. Strings are spread into arrays by the
  prelude's `iter` wherever an iterator is taken. The module comment lists
  these; add them back to the grammar as they land.
- Every `print` gets one string from the script's `sh` helper, so a
  generated script is also a valid `tests/diff` file:
  `GEN_FEATURES_DIR=<dir>` writes each one out for a `ferrojs-diff` run
  against Node, and `GEN_FEATURES_DUMP=1` prints scripts and outcomes.
- Registered in `fuzz/Cargo.toml`, so `tools/fuzz.sh smoke` (the gate)
  runs it.

## Bug found and fixed

A named class expression in a field initializer panicked the compiler:
`class A { f = class B {}; }` (also static fields, and nested) hit
`expect("a binding of this function")` in `init_binding`. Field
initializers compile to a synthetic function with no registers of the
enclosing function, and the class's name binding, unreferenced or
referenced only from its own class body, was given a register in the
enclosing function. It now counts as captured
(`ClassScan::field_decls` in `crates/ferrojs-compiler/src/codegen/class.rs`,
used in `Analysis::new`), so it lives in the class environment like every
reference inside a field initializer already did. Regression cases:
six in `classes_match_node` (`crates/ferrojs-vm/tests/scripts.rs`,
checked against Node with and without GC stress; the test panics on
`main`) and `tests/diff/objects/class-field-class-names.js`.

## Checked against Node

Two batches of generated scripts (275 and 344 files) went through
`ferrojs-diff --engine ferrojs`. After the fix and the exclusions above,
every remaining difference traced back to one known gap: the unfinished
string iterator, reached through a string default inside a nested array
pattern or a string held in a variable (`let [a] = v0`). No other engine
difference was found. A 10-minute run of the target (1,151 scripts)
found nothing more.

## Gate

All passed on the branch (2026-12-28):

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`
  (workspace and `fuzz/`)
- `cargo test --release`: 448 passed, 0 failed
- Test262: **36,333 passing**, 0 newly passing, 0 regressions
- `ferrojs-diff`: node 65/65 match; ferrojs 56 match, 0 differ,
  4 pending, 5 skipped
- `tools/fuzz.sh smoke`: all 17 targets, no crash (`gen_features`
  27 runs in 10 s)
- `tools/bench.sh check --write`: 54 benchmarks, none slower than 3%
  (baseline rewritten with the new counts, all within ±0.1%)
- `tools/dispatch-flat.sh`: ok
- `tools/miri.sh`: skipped as allowed (no nightly here; `ferrojs-core`
  unchanged against `origin/main`), so no CI Miri run is needed
- `tools/deny.sh`: advisories, bans, licenses, sources ok

No independent review: the change touches `ferrojs-compiler`, not
`ferrojs-core`, `unsafe` code, the GC or the JIT (AUTOPILOT step 10).
