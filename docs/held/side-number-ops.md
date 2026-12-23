Status: HELD

# Side task: `number_ops` fuzz target

Built: a libFuzzer target, `fuzz/fuzz_targets/number_ops.rs`, for the
number arithmetic every tier shares (`ferrojs_bytecode::number`, ECMA-262
§6.1.6.1). It checks the code against references written separately in
the target:

- `to_uint32` / `to_int32` (§7.1.6, §7.1.7) against exact integer
  arithmetic on the double's bits;
- `&`, `|`, `^`, `<<`, `>>`, `>>>` against that reference;
- `%` (Number::remainder, §6.1.6.1.6) against an exact remainder computed
  on the operands' integer significands, so every bit is checked,
  subnormals and signed zeros included;
- `**` (Number::exponentiate, §6.1.6.1.3) against the spec's table of
  special cases, the sign rule for negative bases, and exact integer
  powers up to 2^53;
- `>`, `<=`, `>=` (NaN compares false) and the unary operators;
- the int32 fast paths (`numeric_int`, `unary_int`): when they answer, the
  double path gives the same `Value` bit for bit, and they decline only
  results that are not int32 (or for `/` and `**`, which have none).

Operands come from a tag byte: a table of special values, a small
integer, an int32, or raw bits. A 120 s run (27 M inputs) found nothing.
Two deliberate bugs put into `number.rs` (remainder as
`a - b*trunc(a/b)`, and `-1 % 1` returning int 0 instead of `-0`) were
each caught within 15 inputs; both were reverted. No engine code changed.

Also: a row in `fuzz/README.md` and a `[[bin]]` entry in `fuzz/Cargo.toml`
(other side branches add rows and entries next to the same lines; a
combining run keeps all of them).

Builds on: `origin/main` at 073fc6a only. Touches no lane's files.

Decisions: none.

Gate (all on this branch): fmt, clippy, `cargo test --release` (all
pass), Test262 12313 passing (0 new, 0 regressions), jsdiff node 17/17
match and ferrojs 2 match / 1 pending / 14 skipped, fuzz smoke (6
targets, no crash), bench check (27 benchmarks, none slower; baseline
rewritten by `--write` with noise-level counts), dispatch-flat ok, Miri
skipped (`ferrojs-core` unchanged), cargo-deny ok. No independent review:
the change is a fuzz target outside `ferrojs-core`, with no `unsafe`.

Test262: 12313.
