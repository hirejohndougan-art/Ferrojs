Status: HELD

# Side task: Array differential corpus, ArraySetLength conversion fix (`hold/side-array-corpus`)

## What was built

- `tests/diff/arrays/`: five corpus files checked against Node.js:
  `length.js` (the length setter, ToUint32 checks, index 2^32 - 2,
  non-writable length, non-configurable elements, frozen and sealed
  arrays), `holes.js` (which methods visit, keep or fill holes, holes
  seeing `Array.prototype`), `generic.js` (methods on array-likes,
  strings, primitives and `arguments`, ToLength), `copying.js` (slice
  and splice clamping, concat and `Symbol.isConcatSpreadable`,
  includes vs indexOf, `at`, `fill`) and `sort.js` (stability, the
  default UTF-16 order, comparator coercion, undefined and holes last,
  errors).
- Two pending files (listed in `tests/diff/pending.txt`) for what isn't
  built yet, both Phase 2: `pending-methods.js` (`copyWithin`, `flat`,
  `flatMap`, `toReversed`, `toSorted`, `toSpliced`, `with`) and
  `pending-accessors.js` (accessor elements, which can't be defined yet).
- Bug fix found by the corpus: setting an array's `length` to a string,
  boolean, null or object (`a.length = '2'`,
  `Object.defineProperty(a, 'length', { value: '1' })`) failed cleanly
  (threw `undefined`) instead of converting it; the comment still said
  ToNumber would come with 1.13d. `define_array_length`
  (`crates/ferrojs-vm/src/builtins/props.rs`) now follows ArraySetLength
  (§10.4.2.4) steps 3-5: ToUint32 then a second ToNumber (an object's
  `valueOf` runs twice, as in Node), a RangeError when they differ, and
  the old length and its writability are read only after the
  conversions (a `valueOf` that freezes or grows the array is seen).
  Test: `assigning_a_converted_length_matches_node` in
  `crates/ferrojs-vm/tests/builtin_array.rs` (11 cases, heap verifier
  and GC stress).

Other findings, not fixed here (noted for later runs):
- `Array.from` and `Array.prototype.toLocaleString` are missing.
- A "clean failure" for an unfinished built-in throws `undefined`, so a
  script's `catch (e) { e.name }` turns it into a TypeError about
  undefined.

## Builds on

`main` at 0631f4e. Touches `ferrojs-vm` only (no `ferrojs-core`, no
`unsafe`, no GC), so no Miri run or independent review is required.
No decision entry (D-125 to D-139 are all used by `hold/` branches;
the fix follows the spec and needs none).

## Gate

All steps pass on the branch: fmt, clippy, `cargo test --release`,
Test262, differential (node self-check 71/71 match; ferrojs 60 match,
0 differ, 6 pending, 5 skipped), fuzz smoke (16 targets), bench
(54 benchmarks, none slower than 3%; baseline rewritten), dispatch-flat,
Miri (skipped: `ferrojs-core` unchanged), cargo-deny.

## Test262

36,427 passing runs (36,333 before, +94 new, 0 regressions); the new
passes are in the baseline.
