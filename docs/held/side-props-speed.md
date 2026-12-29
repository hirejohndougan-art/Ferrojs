Status: HELD

# Side task: faster `o.name` and `o.name = v` (`hold/side-props-speed`)

Run of 2026-12-28 13:12 UTC (scheduled autopilot, merge hold). Every lane
task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD and no lane branch
had stopped, so this run took a small speed fix for code on `main`
(step 3b): D-131 and D-135 list `accessors` (+4.6%), `many_props` (+6.9%)
and `properties` (+3.2%) as slowdowns nobody had traced.

## What was built

Callgrind on the `accessors` loop showed about 15,000 instructions per
iteration, a quarter of them in `Interp::key`: every named access copied
the name constant (already an interned atom) into a fresh `Vec<u16>`,
then SipHashed it to find the same atom again (`find_atom` on get,
`atom_units` on set).

- `crates/ferrojs-vm/src/string.rs`: `is_plain_key`. An atom that is not
  an array index, not `length` and on none of the unfinished built-in
  name lists (`__proto__` is on one) can be used as a key just as it
  stands. Decided on first use and cached in two string header bits
  that nothing else reads (`KEY_CHECKED`, `PLAIN_KEY`, bits 12 and 13),
  so atoms made at run time and never used as `o.name` cost nothing.
- `crates/ferrojs-vm/src/interp.rs`: `rt_get_property` and
  `rt_set_property` take the plain atom directly when the base is an
  ordinary object (`object::get`; `put_atom`, which is `put` without
  interning the key). Every other case goes the old way. A string key
  is looked up once (`string_key`) instead of twice.
- `crates/ferrojs-vm/src/builtins/unfinished.rs`: `names_unfinished`.
- Tests: `crates/ferrojs-vm/tests/plain_keys.rs` (which atoms are plain,
  the cached answer, interning unchanged, non-atoms never plain, under GC
  stress and the heap verifier); `tests/diff/objects/named-keys.js` (own,
  inherited and shadowed data; getters and setters with the base as
  receiver; strict and sloppy refusals; index-like, `length`, built-in,
  long and non-ASCII names; primitive bases), which matches Node.

Benchmarks (instruction counts): `accessors` -33.2%, `properties` -39.0%,
`many_props_n` -0.4%, `many_props_2n` -0.35%; none slower than 3%.
Baseline updated.

## Review

One independent review (Opus 5.5, had not seen the work): nothing
serious. It checked OrdinaryGet and OrdinarySet step by step, every
special case of the bypassed path, and that bits 12/13 of string headers
are unused. Two of its nits were taken (use `object::get`; a comment that
proxies and typed arrays must stay out of the fast path when they
arrive). Left: a plain atom on a primitive base (`'s'.charAt`) still
takes the old path.

## Builds on

`main` at 0631f4e (the merged Phase 1 work, D-135). Touches only
`ferrojs-vm` (interp.rs, string.rs, builtins/unfinished.rs,
builtins/mod.rs); `ferrojs-core` is unchanged. May conflict textually
with `hold/side-global-corpus` and `hold/side-call-speed` in interp.rs
(different functions).

## Gate

All steps pass: fmt, clippy, `cargo test --release`, Test262 (36333
passing, 0 newly passing, 0 regressions), the differential test on Node
(65 files, 65 match) and FerroJS (56 match, 0 differ, 4 pending,
5 skipped), fuzz smoke, benchmarks (54, none slower), dispatch, Miri
(skipped: no nightly here, `ferrojs-core` unchanged), cargo-deny.

Decisions: none (D-125 to D-139 are all taken, and the change sits
inside the accepted string-cell design).
