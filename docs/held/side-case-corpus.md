Status: HELD

# Side task: case-mapping corpus (`hold/side-case-corpus`)

Run of 2026-12-25 23:12 UTC (scheduled autopilot, merge hold). Every lane
task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD and none had
stopped, so this run took a side task: more tests for code on `main`.
`String.prototype.toUpperCase` / `toLowerCase` (task 1.13e, D-076) had
one line of coverage in the differential corpus.

## What was built

- New corpus file `tests/diff/builtins/string-case.js` (matches Node):
  - the full special-casing mappings that grow a string (ß, ŉ, ǰ, ΐ, ΰ,
    the ﬀ–ﬆ and Armenian ligatures, ẖ, ὐ, ᾶ, ᾳ, ᾀ), ẞ → ß, and İ →
    i + U+0307;
  - mappings that leave their block (ı, ſ, K, Å, Ω, ͅ), the titlecase
    digraphs ǅ/ǲ, Cherokee, Glagolitic, Georgian Asomtavruli ↔ Nuskhuri;
  - 24 Final_Sigma cases: cased letters before and after, Case_Ignorable
    characters on both sides (`.`, `'`, `:`, U+0301, U+00AD, U+02B0),
    digits, spaces, consecutive sigmas and astral cased letters;
  - astral letters (Deseret, Osage, Old Hungarian, Adlam) and an
    uncased mathematical letter; lone and reversed surrogates passing
    through unchanged;
  - `toLocaleUpperCase` / `toLocaleLowerCase` without arguments, the
    functions' `length` and `name`, and coercion of `this` (booleans,
    numbers, objects with `toString` / `valueOf`, String wrappers, and
    TypeError for null, undefined and Symbol, an abrupt `toString`);
  - a checksum, growth count, idempotence count and round-trip count of
    both mappings over U+0000–058F (Latin, Greek, Cyrillic, Armenian).

No engine change and no decision entry (D-125 to D-139 are all used by
hold/ branches).

## Finding: FerroJS's case data is Unicode 17, Node 22's ICU is older

The first version of the checksum loop differed from Node 22.24 on
U+0277 and U+027C: FerroJS uppercases them to U+A7DD and U+A7E2. The
same holds for U+AB4B/AB4C (→ U+AB6C/AB6D). These are Unicode 17
additions: the mappings come from Rust's standard library (rustc
1.100.1), which is on Unicode 17, while Node's ICU is not yet. That is
not a FerroJS bug (ECMA-262 asks for the latest Unicode), so the loop
skips the IPA block (U+0250–02AF) and the file uses only characters
whose mappings are stable since Unicode 8.

Left for later: `builtins/unicode_case.rs` holds Case_Ignorable from
Unicode **16.0** while the mappings and Cased come from the standard
library's Unicode 17, so Final_Sigma uses two Unicode versions. A future
run could regenerate the table from Unicode 17's
DerivedCoreProperties.txt.

## What it builds on

`origin/main` at 0631f4e (the merged Phase 1 work, D-135). Adds one
corpus file and this note; touches no code, so no lane or side branch
conflicts with it.

## Gate (all on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`:
  pass. `cargo test --release`: 448 passed, 0 failed.
- Test262: **36,333 passing**, 0 newly passing, 0 regressions (baseline
  unchanged).
- `jsdiff --engine node`: 65 of 65 match. `jsdiff --engine ferrojs`:
  65 files, 56 match, 0 differ, 4 pending, 5 skipped (the new file
  matches).
- `tools/fuzz.sh smoke`: pass (16 targets).
- `tools/bench.sh check --write`: 54 benchmarks, none slower than 3%.
  The rewritten baseline differed from `main` only by a few instructions
  of noise (no code changed), so it was not committed.
- `tools/dispatch-flat.sh`: flat. `tools/deny.sh`: advisories, bans,
  licenses, sources ok.
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no CI Miri run
  needed).
- No independent review: no `ferrojs-core`, `unsafe`, GC or JIT change
  and the task is not marked risky (AUTOPILOT.md step 10).
