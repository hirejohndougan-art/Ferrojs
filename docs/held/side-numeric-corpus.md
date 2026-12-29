Status: HELD

# side-numeric-corpus: differential corpus for numeric edge cases

Side task (autopilot step 3b), branch `hold/side-numeric-corpus`, started
from `origin/main` at 0631f4e (the Phase 1 merge, D-135). Not merged:
John's merge hold. Run of 2026-12-29 17:12 UTC.

## What was built
Four new files in `tests/diff/numeric/` (no engine code changed):
- `exponent.js`: `**`, `**=` and `Math.pow` through every case of
  Number::exponentiate (ECMA-262 6.1.6.1.3) where the spec departs from
  C/IEEE `pow`: `1 ** Infinity` and `(-1) ** ±Infinity` are NaN, NaN base
  with zero exponent is 1, signed zeros and infinities as bases with odd,
  even and fractional exponents, right associativity, ToNumeric order.
- `remainder.js`: `%` and `%=` (Number::remainder, 6.1.6.1.6): sign of
  the dividend, -0 results, NaN and infinite operands, fractions,
  subnormals, huge dividends, coercions, integer loops.
- `int32.js`: ToInt32/ToUint32 (7.1.6, 7.1.7) through `|`, `&`, `^`, `~`,
  `<<`, `>>`, `>>>` and their compound forms: wrap-around at 2^31/2^32,
  2^53 and beyond, NaN/Infinity, shift counts masked to five bits,
  valueOf call order.
- `negative-zero.js`: -0 through unary minus, `+ - * /`, Math functions,
  number parsing, string conversion, comparisons, property keys,
  `++`/`--` and loops (printed with `Object.is`).

FerroJS already matches Node.js 22 on all four files: no bug found, but
these paths (several of which are easy to get wrong when a faster tier
or a Rust `powf`/`%` shortcut lands) are now guarded by the gate.

## What it builds on
Phase 1 on main: the interpreter's arithmetic and bitwise ops, `Math`
(1.13), number conversions and formatting (1.13d, 1.13h).

## Gate (2026-12-29, on this branch)
- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`: ok
- `cargo test --release`: all pass
- Test262: 36333 passing (baseline 36333; 0 new, 0 regressions)
- `ferrojs-diff --engine node`: 68 files, 68 match
- `ferrojs-diff --engine ferrojs`: 68 files, 59 match, 0 differ,
  4 pending (unchanged list), 5 skipped; the 4 new files all match
- `tools/fuzz.sh smoke`: ok
- `tools/bench.sh check --write`: 54 benchmarks, 0 slower; the rewritten
  baseline differed only by noise (<0.03%) and was not committed, since
  this branch changes no code
- `tools/dispatch-flat.sh`: ok
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no CI Miri needed)
- `tools/deny.sh`: advisories, bans, licenses, sources ok

No independent review: corpus files only, nothing on the step-10 list.
Decisions: none.
