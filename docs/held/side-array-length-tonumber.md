Status: HELD

# Side task: array `length` set with values that are not numbers

Branch: `hold/side-array-length-tonumber` (from `main` at 0631f4e).

## What was built

- `crates/ferrojs-vm/src/builtins/props.rs`: ArraySetLength (ECMA-262
  §10.4.2.4 steps 3-5) now converts a new length that is not a number with
  ToUint32 and ToNumber (an object's `valueOf` runs twice, as the spec
  says) and throws a `RangeError` when they disagree. Before this,
  anything but a number fell through to a placeholder from before 1.13d,
  so `a.length = "2"` and `Object.defineProperty(a, "length", { value: "2" })`
  threw `undefined`. The array and the value are kept as temporaries
  during the conversion, and the old length and writability are read
  after it (step 9), since the conversion can run script that shrinks,
  grows or freezes the array. Numbers take the same fast path as before.
- `crates/ferrojs-vm/tests/arrays.rs`: `length_conversions_match_node`,
  21 Node-compared cases, run with the heap verifier and again under GC
  stress (fails without the fix).
- Differential corpus: `tests/diff/builtins/array-length.js` (conversions,
  order of `valueOf`/`toString`, RangeErrors, script changing the array
  mid-conversion, frozen and non-writable lengths, strict mode) and
  `tests/diff/objects/index-keys.js` (array index versus ordinary keys:
  2^32-2 and 2^32-1, `"01"`, `"-0"`, `1.5`, key order, length shrinking
  past non-configurable elements, array-likes).

## What it builds on

1.13a (`Object.defineProperty`, `define_array_length`), 1.13d (ToNumber
and ToPrimitive), 1.13f (array `length` through OrdinarySet). Nothing in
the value representation, heap or GC design changes (no D-062 question).

## Gate

- `cargo fmt --check`, `cargo clippy --all-targets -D warnings`,
  `cargo test --release`: pass.
- Test262: 36,427 passing (36,333 before; +94, 0 regressions; mostly
  `Object.defineProperty`/`defineProperties` on array `length`, plus
  `Array/length` and `staging/sm/Array`). Baseline updated.
- Differential: node vs node 66/66 match; ferrojs 57 match, 0 differ,
  4 pending (unchanged list), 5 skipped; both new files match.
- Fuzz smoke: every target ran, no crashes.
- Benchmarks: 54, none slower than 3% (baseline rewritten with the new
  counts, all within ±0.1%); dispatch-flat: pass.
- Miri: skipped locally (no nightly); `ferrojs-core` is unchanged.
- cargo-deny: advisories, bans, licenses, sources ok.
- Independent review (Opus 5.5 subagent): no serious findings; spec steps,
  GC rooting (temps popped on success and throw) and the fast path
  checked. Its one minor note (a comment's step number) is fixed.

Decisions: none (D-125 to D-139 are all used on hold/ branches; this
change needed no new decision).
