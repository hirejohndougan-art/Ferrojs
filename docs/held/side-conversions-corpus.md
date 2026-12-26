Status: HELD

# Side task: conversions corpus (and a computed-key ordering fix)

Branch `hold/side-conversions-corpus`, built from `origin/main` at 0631f4e
on 2026-12-26 by a scheduled autopilot run (merge hold in force).

## What was built

- `tests/diff/conversions/`, four new differential files (all match Node):
  - `to-primitive.js`: ToPrimitive / OrdinaryToPrimitive. Method order per
    hint (default, number, string), fall-through when a method returns an
    object, the TypeError when both do, non-callable methods skipped,
    `Symbol.toPrimitive` priority and the hint it gets, its error cases
    (object result, non-callable, `undefined`/`null` ignored), inherited
    methods, arrays and plain objects.
  - `number-string.js`: ToNumber on 45 string edge cases (whitespace incl.
    NBSP/BOM, signs, radix prefixes, `Infinity` spelling, `1_000`, overflow
    and underflow), ToNumber of symbols (TypeError in every path), ToString
    of numbers (exponent thresholds, `-0`, extremes), ToBoolean, and
    ToInt32/ToUint32 through bitwise and shift operators.
  - `wrappers.js`: `String`, `Boolean` and `Symbol` wrapper objects: index
    and `length` descriptors, read-only indices (sloppy and strict),
    deletion, own keys, `this` boxing in sloppy vs strict methods,
    `valueOf`/`toString` receiver checks, `Object.prototype.toString` tags,
    `new Symbol` and wrapper-as-key. (No `for-in`: main can't run it yet;
    `Object.keys` checks the same order.)
  - `property-keys.js`: ToPropertyKey of every primitive type, canonical
    array indices (`'02'`, `'2.0'`, `-1`, 2^32-1), and the order of base
    evaluation, key conversion and right-hand side in assignment, read,
    compound assignment, `++`, `in`, `delete`, object literals and throwing
    keys; `Symbol.toPrimitive` on a key gets hint "string" and may return a
    symbol.
- **Bug fix found by the corpus**: an object literal's computed key was
  converted with ToPropertyKey only when the property was defined, after
  the value expression ran. ECMA-262 §13.2.5.4 (ComputedPropertyName)
  converts the key first. `codegen.rs` `object_literal` now emits
  `ToPropertyKey` right after evaluating a computed key (data properties
  and accessors), as `class.rs` and `destructure.rs` already did.
  Regression tests: `crates/ferrojs/tests/computed_keys.rs` (fails without
  the fix, both with and without GC stress).
- The toy context in `ferrojs-bytecode/src/testing.rs` now answers
  `rt_to_property_key` for primitive keys (it failed before, which broke
  two compiler script tests once the op was emitted).

## Builds on

Main as merged (D-135): 1.13c symbols, 1.13d ToPrimitive and wrappers,
1.13a `Object` reflection, the existing `ToPropertyKey` op (destructuring).
No new decision: the fix follows the spec and the pattern already accepted
for classes and destructuring.

## Gate (2026-12-26, all passed)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`
- `cargo test --release`: 450 passed, 0 failed
- Test262: **36,337 passing** (36,333 before, +4, 0 regressions). New:
  `language/expressions/object/computed-property-name-topropertykey-before-value-evaluation.js`
  and `staging/sm/expressions/object-literal-computed-property-evaluation.js`,
  each default and strict. Baseline updated.
- Differential: node vs node 68/68 match; ferrojs 59 match, 0 differ,
  4 pending, 5 skipped (the 4 new files all match)
- `tools/fuzz.sh smoke`: no crashes
- `tools/bench.sh check --write`: 54 benchmarks, none slower than 3%
  (all within ±0.02%); baseline rewritten
- `tools/dispatch-flat.sh`: ok
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no CI Miri needed)
- `tools/deny.sh`: advisories, bans, licenses, sources ok
- Independent review: not required (no `ferrojs-core`, `unsafe`, GC or JIT
  change; not a risky task).

## Merging

Touches `crates/ferrojs-compiler/src/codegen.rs` (6 lines in
`object_literal`) and `crates/ferrojs-bytecode/src/testing.rs` (one stub);
everything else is new files plus the two baselines. Re-run Test262 and the
benchmarks when combining; the baseline lines above are the only Test262
change.
