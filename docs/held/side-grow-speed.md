Status: HELD

# Side task: faster element writes and string concatenation (`hold/side-grow-speed`)

**What was built.** Two of the slowdowns D-131 and D-135 list, traced
with Callgrind and fixed in `ferrojs-vm` (decision D-139):

- `elements::set` writes a new element into a hole of a plain dense
  store in place (no non-writable element made yet, object extensible,
  writable `length` at or past an array's end), and no longer repeats the
  own-element lookup when the fast path has already seen the element is
  absent. Before, only an array's next index took the fast path.
- `concat_values` looks up and validates each string cell once when both
  operands are strings (it did each twice).
- New corpus file `tests/diff/objects/element-writes.js`: holes, writes
  past the end, non-extensible objects, non-writable `length`, frozen
  prototypes, sloppy-mode refusals, lengths around the rope threshold.

**Builds on.** `main` at 0631f4e (the merged Phase 1 work, D-135). Only
`crates/ferrojs-vm/src/elements.rs` and `crates/ferrojs-vm/src/interp.rs`
change; `ferrojs-core` is unchanged.

**Gate.** All steps pass on this branch: fmt, clippy, `cargo test
--release`, Test262, the differential test on Node and FerroJS (65 files,
65 match), fuzz smoke, benchmarks (54, none slower than 3%; baseline
rewritten with the new counts), dispatch, Miri (skipped: no nightly here,
`ferrojs-core` unchanged), cargo-deny. No independent review: the change
touches none of the areas AUTOPILOT.md step 10 lists.

**Benchmarks.** `index_grow_n` 5,790,315 -> 4,510,434 (-22.1%),
`concat_n` 2,454,007 -> 2,101,632 (-14.4%), `concat_index_n` -5.9%,
`array_grow_n` -2.9%, `global_strings` -1.5%; nothing slower.

**Test262.** 36333 passing (+0 against `main`, no regressions).
