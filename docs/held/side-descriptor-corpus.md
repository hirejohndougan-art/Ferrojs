Status: HELD

# Side task: property-descriptor corpus and an ArraySetLength fix

Branch `hold/side-descriptor-corpus`, built on `origin/main` at 0631f4e
(the merged Phase 1 work, D-135). Touches no file a lane task owns.

## What was built

- `tests/diff/descriptors/` (4 new differential files, all match Node):
  - `define.js`: `Object.defineProperty` defaults, redefinition rules for
    non-configurable properties (SameValue, NaN, -0, writable to
    non-writable only), data/accessor conversion, invalid descriptors,
    descriptor fields read through the prototype chain in spec order,
    ToPropertyKey, `defineProperties` reading every descriptor first.
  - `integrity.js`: `preventExtensions`, `seal`, `freeze` and their
    tests on objects, arrays and primitives; sloppy vs strict failures;
    non-writable and setter properties on the prototype;
    `setPrototypeOf` on non-extensible objects.
  - `reflection.js`: `getOwnPropertyNames` order (index edge cases
    2^32-2 / 2^32-1, "-1", "01"), descriptors of built-ins, functions,
    classes and string primitives, `propertyIsEnumerable`,
    `getOwnPropertyDescriptors`, fresh descriptor objects.
  - `array-length.js`: ArraySetLength by assignment and by
    `defineProperty`, non-writable length, shrinking blocked by a
    non-configurable element, growth by defining past the end.
- **Bug fix** (`crates/ferrojs-vm/src/builtins/props.rs`): assigning or
  defining an array `length` that is not a number (`a.length = '3'`,
  `true`, `null`, an object with `valueOf`) failed with an internal error
  ("Uncaught undefined") instead of following ECMA-262 §10.4.2.4 steps
  3-5. `define_array_length` now converts with ToUint32 and then ToNumber
  (two conversions, as the spec and Node do), throws a RangeError unless
  they agree, and only then reads the old length and its writability
  (step 7), so changes made by `valueOf` are honoured. `a` and the value
  are kept as temporaries across the conversions; number lengths take the
  old path with no temporaries. The bug is also on `hold/combined`.
- 8 Node-compared cases (with and without GC stress) in
  `crates/ferrojs-vm/tests/builtin_object.rs`, including valueOf that
  allocates, valueOf that makes the length non-writable (sloppy and
  strict), and the double conversion count.

Two parts of the corpus were left out because `main` lacks the features:
`for-of`/`for-in` (task 1.12d, held) and object spread (1.12b, held).

## Gate (all passed on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --release`: pass.
- Test262: **36427 passing**, 94 newly passing (built-ins/Object/
  defineProperty 38, defineProperties 38, staging/sm/Array 10,
  built-ins/Array/length 6, built-ins/Array 2), 0 regressions; baseline
  updated.
- `jsdiff --engine node`: 68/68 match. `jsdiff --engine ferrojs`: 59
  match, 0 differ, 4 pending (unchanged list), 5 skipped.
- `tools/fuzz.sh smoke`: 16 targets, no crash.
- `tools/bench.sh check --write`: 54 benchmarks, none >3% slower
  (baseline rewritten with the new counts). `tools/dispatch-flat.sh`:
  pass.
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no nightly here).
- `tools/deny.sh`: advisories, bans, licenses, sources ok.

## Review

An independent Opus 5.5 reviewer checked GC rooting (including
`Object.defineProperties` with later descriptors under GC stress), the
spec steps of ArraySetLength and array [[DefineOwnProperty]], and the hot
path: nothing serious. Minor notes, no code change needed: a class field
named `length` on an Array subclass converts the value twice before the
TypeError, per spec, while Node converts zero times (kept out of the
differential corpus); `to_number` on a BigInt would `fail()` rather than
throw, unreachable until BigInt literals exist.

## Decisions

None (a spec bug fix; D-125 to D-139 are all used by other hold/
branches).
