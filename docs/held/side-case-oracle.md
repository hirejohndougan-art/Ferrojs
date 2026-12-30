Status: HELD

# side-case-oracle: case mappings checked against Rust's; Case_Ignorable brought up to the standard library's Unicode 18.0

Branch `hold/side-case-oracle`, from `origin/main` at 0ee91f9
(2026-12-29, after the D-140 merge). Side task (autopilot run
2026-12-30 09:12 UTC); no lane task was stopped or stale, all 17 are HELD.

## What was wrong

`toLowerCase` takes the case mappings and Cased from Rust's standard
library, but decides Final_Sigma (Σ → ς at the end of a word) with its
own Case_Ignorable table, which 1.13e copied from Unicode 16.0. The
toolchain's standard library is on Unicode 18.0
(`char::UNICODE_VERSION`), which made 141 more code points
case-ignorable (among them U+0558, U+1ACF–U+1AE8, U+107BB–U+107BF,
U+10EC5, U+11B60, U+16FF2 and U+16FF3). Next to one of them a Σ lowered to the wrong form:
`'\u0558\u03A3'.toLowerCase()` gave `ς` (should be `σ`), and
`'A\u03A3\u0558'.toLowerCase()` gave `σ` (should be `ς`). Nothing
on main tested case results against a reference: the `string_methods`
fuzz target only checks that the receivers agree, because the results
depend on the Unicode version.

## What was built

- `crates/ferrojs-vm/src/builtins/unicode_case.rs`: the table now
  holds the standard library's own Case_Ignorable (468 ranges), derived
  from its behavior: `c` is case-ignorable exactly when the Σ in "AcΣ"
  lowers to ς and the one in "cΣ" does not (Rust's `to_lowercase`
  applies Final_Sigma from its internal Case_Ignorable and Cased). A new
  unit test, `case_ignorable_matches_the_standard_library`, re-derives
  the table and, if it differs, fails and prints the replacement. A
  toolchain update that moves the Unicode version therefore shows up as
  one failing test with the fix in its message, not as wrong output.
  No new decision: this stays inside D-076 (the mappings and Cased come
  from the standard library; the table was meant to match them). The
  D-125–D-139 range is used up on hold/ branches anyway.
- `crates/ferrojs/tests/case_mapping.rs` (new): `toLowerCase`,
  `toUpperCase`, `toLocaleLowerCase` and `toLocaleUpperCase` against
  `str::to_lowercase` / `str::to_uppercase`:
  - every Unicode scalar value in the three places Final_Sigma looks
    (`cΣ`, `AcΣ`, `AΣc`), in chunks of 0x2000 code points;
  - 24 hand-picked sequences (runs of case-ignorables on both sides,
    astral cased and case-ignorable code points, titlecase, Σ runs,
    code points that grow when mapped, U+0558), as flat strings,
    `String` wrappers and ropes, under GC stress;
  - lone surrogates: kept, and they end a Final_Sigma scan.
  On main's table the exhaustive test fails at U+0558.
- `fuzz/fuzz_targets/case_mapping.rs` (new target, in `fuzz/Cargo.toml`):
  strings from a 40-entry table of case-relevant code points, any scalar
  value or a lone surrogate, as a flat string, rope or wrapper; all four
  methods compared with Rust (lone surrogates kept, the runs between them
  mapped). 112,185 runs in 60 s found nothing on this branch; against
  main's table it fails within 125 runs (𐐀, U+10EC5, Σ).

## What it builds on

1.13e (string methods, D-076) and D-067 ropes, as on main. Touches no
lane's files. `ferrojs-core` is unchanged, so no Miri run was needed
(`tools/miri.sh` skipped it as unchanged against origin/main).

## Gate

The full gate passed on fee8916 (the code commit; this note adds only
this file):

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --release`: pass.
- Test262: 36473 passing, 0 newly passing, 0 regressions (baseline
  unchanged).
- Differential: node vs node 170/170 match; ferrojs vs node 139 match,
  0 differ, 12 pending, 19 skipped.
- `tools/fuzz.sh smoke`: pass, new target included.
- `tools/bench.sh check --write`: 92 benchmarks, 0 slower than 3%,
  0 missing. The `--write` rewrote the baseline with this machine's
  counts, including drift on unchanged benchmarks; this branch changes
  no benchmarked path, so the baseline file is left as main's (the
  combined branch keeps main's baseline, D-140).
- `tools/dispatch-flat.sh`: pass. `tools/miri.sh`: skipped,
  `ferrojs-core` unchanged. `tools/deny.sh`: pass.
- Independent review: not required (no `ferrojs-core`, `unsafe`, GC or
  JIT code; not a risky task).
