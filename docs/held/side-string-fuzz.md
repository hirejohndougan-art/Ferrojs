Status: HELD

# Side task: `string_methods` fuzz target (`hold/side-string-fuzz`)

Run of 2026-12-26 07:12 UTC (scheduled autopilot, merge hold). Every
lane task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD and none had
stopped, so this run took a side task (step 3b): a fuzz target for code
on `main` that had none. `String.prototype` (task 1.13e, D-076) had unit
tests, Test262 and a differential corpus, but no fuzz target, and it
has two copies of several methods: an in-place path for a primitive
string `this` (`at`, `charAt`, `charCodeAt`, `codePointAt`, `slice`,
`substring`, `substr`, `startsWith`, `endsWith`, `includes`,
`indexOf`) and the general path for any other `this`.

## What was built

- `fuzz/fuzz_targets/string_methods.rs`, registered in
  `fuzz/Cargo.toml` (so `tools/fuzz.sh smoke` runs it in the gate):
  - The input picks a haystack (up to 48 units) and a needle (a slice of
    the haystack, or up to 6 units of its own) from an alphabet of trap
    units: ASCII, every WhiteSpace and LineTerminator code point, U+180E,
    U+200B and U+0085 (not white space), lone high and low surrogates
    and a pair, `ß`, `İ`, `Σ`, `σ`, U+0000, U+FFFF. Then up to 24 calls,
    each with arguments from a pool of 24: small and negative integers,
    fractions, `NaN`, both infinities, `-0`, `undefined`, `null`,
    `true`, `'4'` and `1e9`.
  - Each call runs on three receivers with the same text: a flat string
    (`String.fromCharCode.apply`), a rope of the same units made by `+`
    from two halves at an input-chosen cut (flattened by its first
    call), and a `new String` wrapper. All three must agree.
  - For everything but the case mappings, the result must also equal a
    model written from ECMA-262 §22.1.3 (and Annex B `substr`,
    `trimLeft`/`trimRight`): `at`, `charAt`, `charCodeAt`,
    `codePointAt`, `indexOf`, `lastIndexOf`, `includes`, `startsWith`,
    `endsWith`, `slice`, `substring`, `substr`, `padStart`/`padEnd`
    (with and without a fill), `repeat` (including the `RangeError`s and
    `''.repeat(1e9)`), `split` with a string and with `undefined` and
    every limit, `isWellFormed`, `toWellFormed`, `trim`, `trimStart`,
    `trimEnd`, `concat`. Results cross into Rust as an ASCII encoding
    (code unit lists), so lone surrogates are compared exactly.
  - Case mappings depend on the Unicode version, so they are only
    compared across the three receivers, plus length for ASCII input.
  - GC stress is on when the input asks for it and is short.
- Checked that the assertions bite: with `lastIndexOf`'s model broken
  on purpose, the target failed within 90 runs.

## What it builds on

`main` at 0631f4e (the merged Phase 1 work, D-135). Only `fuzz/`
changes; no engine code, `ferrojs-core` unchanged. No decision entry
was needed (D-125 to D-139 are all taken by other `hold/` branches).

## Gate

All steps pass on this branch: fmt, clippy, `cargo test --release`,
Test262, the differential test on Node (64 files, 64 match) and FerroJS
(55 match, 4 pending, 5 skipped), fuzz smoke (every target, the new one
included), benchmarks (54, none slower than 3%), dispatch-flat, Miri
(skipped locally: no nightly here, `ferrojs-core` unchanged), deny.
The bench step rewrote a few counts by a few instructions of Valgrind
noise. No engine code changed, so the baseline was left as it was. Long
runs of the new target: about 34,000 inputs over 20 minutes, no failures.
No independent review: the change is outside step 10's list (no
`ferrojs-core`, `unsafe`, GC or JIT code).

Test262: 36333 passing (unchanged; 0 newly passing, 0 regressions).
