Status: HELD

# Side task: `number_convert` fuzz target, two StringToNumber fixes

Branch: `hold/side-number-fuzz` (from `origin/main` at 073fc6a). Built by a
scheduled autopilot run on 2026-12-23 under John's merge hold; not merged.

## What was built

- `fuzz/fuzz_targets/number_convert.rs`: a libFuzzer target for
  `ferrojs_bytecode::number`, checked against references written
  separately in the target:
  - `string_to_number` against a StringNumericLiteral grammar matcher
    that trims with the spec's own whitespace list (the listed code points
    plus every category Zs code point), takes decimal values from Rust's
    correctly rounded parser, and converts non-decimal literals exactly
    to a decimal string first (schoolbook base 10^9); padding with
    whitespace must not change the value;
  - `to_js_string` round-trips through `string_to_number` (−0 → "0"), equals
    Rust's shortest positional form for 1e-6 ≤ |x| < 1e21, and otherwise
    has the same shortest digits and exponent in the spec's layout;
  - `array_index_of_number` and `array_index_of_units` agree with each
    other and with CanonicalNumericIndexString.
  Three modes from the first byte: f64 bits (plus its truncation and next
  value), raw UTF-8, and text from a token alphabet (grammar pieces,
  digits, Zs characters and look-alikes such as U+0085, U+180E, U+200B).
- Two bugs it found or exposed, fixed in `crates/ferrojs-bytecode/src/number.rs`
  with unit tests:
  - `is_js_whitespace` used `char::is_whitespace` for non-ASCII, which also
    takes U+0085 (NEL, a control character): `+"\u0085"` gave 0 instead of
    NaN. Now an explicit Zs list. The fuzz target found this within its
    first second against the old code. Lanes 1.13d/1.13e use this
    function for `String.prototype.trim` and friends, so they inherit
    the fix when combined.
  - Hex, octal and binary literals were rounded at every digit, so
    `+"0x1fffffffffffff1"` was off by one ulp. Now `non_decimal_to_number`
    keeps the digits exactly in a `u128` (121+ bits, then a sticky bit)
    and rounds once, ties to even, as the spec's 𝔽(MV) requires.
- `tests/diff/basics/number-parsing.js`: the same cases against Node
  (matches).
- `fuzz/Cargo.toml` (new `[[bin]]`, no new crates) and a row in
  `fuzz/README.md`.

## What it builds on

The number semantics module from Phase 1 (D-013 corpus, D-014 fuzzing).
`number.rs` is not changed on any other `hold/` branch as of this run;
the only overlap is the regenerated `conformance/bench-baseline.txt`
(instruction-count noise, all within ±0.03%).

## Gate

All steps passed on this branch: fmt, clippy `-D warnings`, `cargo test
--release`, Test262, both differential runs (node 18/18 match; ferrojs 3
match, 1 pending, 14 skipped, 0 differ), fuzz smoke (6 targets, incl.
`number_convert` ~0.9M runs; a separate 60 s run did 5.0M with no
failure), bench check (27 benchmarks, none slower), dispatch-flat, Miri
(skipped locally: `ferrojs-core` unchanged, so no CI Miri run is
required), cargo-deny. No independent review: nothing on the step 10
list (no `ferrojs-core`, `unsafe`, GC or JIT code). No decision entry.

Test262: 12313 passing (unchanged; baseline file unchanged).
