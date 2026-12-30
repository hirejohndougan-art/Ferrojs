Status: HELD

# Side task: shift-speed — one memmove for `shift`, `unshift` and `splice`

Branch `hold/side-shift-speed`, built 2026-12-29 by a scheduled run (step 3b:
every lane task was already HELD).

## What was built

`Array.prototype.shift`, `unshift` and `splice` on a dense array already
moved elements inside the store (`elements::move_dense`), but one slot at a
time: a checked `read_u64` and a checked `write_value_bits` per element,
about 5 ns each. A queue drained with `shift`, or a list grown with
`unshift`, took 2 s at 20,000 elements and 33 s at 80,000.

- `ferrojs-core`: `Cage::copy_within` (one `ptr::copy`, both ranges checked
  by `checked_ptr`, with a `// SAFETY:` comment), `Heap::copy_within` (the
  cell write check on both ranges), and `NoGc::move_value_bits`: moves a run
  of value slots inside one cell with one bounds check, as if each had been
  stored through `write_value_bits` in a non-overwriting order.
- `NoGc::BARRIER_ACTIVE` (const, `false`): `move_value_bits` computes the
  barrier's arguments only when it is `true`, and `write_barrier` returns at
  once while it is `false`. A collector that fills in the barrier must set
  it, or its barrier never runs anywhere, which its own tests would catch.
  The doc says a snapshot-at-the-beginning barrier would also need the
  overwritten values, so it must extend `move_value_bits` too.
- `ferrojs-vm`: `elements::move_dense` makes one `move_value_bits` call. Its
  guards are unchanged.

Result: 80,000 `shift`s on an 80,000-element array take 0.61 s instead of
33 s, and the same goes for `unshift` and `splice(0, 0, x)`. That is about
55 times faster. The work is still quadratic, as a memmove queue is in
every engine.

## Tests and benchmark

- Core: `copy_within` with overlapping copies in both directions, across a
  chunk boundary, at unaligned offsets, and with zero length; panics for
  uncommitted memory at either end; `move_value_bits` with the verifier on
  and off; a panic for a range past the cell. All of these run under Miri.
- VM: two GC-stress cases in `tests/builtin_array.rs` that move objects and
  strings and then make garbage, checked against Node.
- Differential corpus: `tests/diff/arrays/moves.js` covers objects and
  strings with garbage in between, holes, frozen arrays, a non-writable
  length, a prototype element, and a non-extensible array. It matches Node.
- Benchmark: `builtins/run.array_moves` (46,592,933 instructions). It is a
  queue of numbers and strings under `unshift`, `splice` and `shift`, and is
  not a scaling pair, because a `shift` queue is quadratic by nature.

## Builds on

`main` at the 2026-12-29 merge of the held side branches (D-140). It touches
only `ferrojs-core` (cage, heap, gc), `elements::move_dense`, and test,
bench and corpus files that the lanes don't touch.

## Decision

The `move_value_bits` / `BARRIER_ACTIVE` contract is recorded here and in
the doc comments, without a decision number. The range this run was given
(D-125 to D-139) is used up on the hold/ branches, and D-140 is on `main`.
Whoever merges should give it the next free number. This is work inside the
accepted heap and barrier design (D-022, D-023, ARCHITECTURE §6.4), not a
change that D-062 reserves for John.

## Gate

Every step passed on this branch:

- fmt, clippy, `cargo test --release`
- Test262: **36,473 passing** (103,348 runs), 0 regressions, 0 new
- differential node/node 171/171; ferrojs 140 match, 0 differ, 12 pending,
  19 skipped
- fuzz smoke
- bench check (93 benchmarks, none slower than 3%; baseline rewritten with
  the new `array_moves`)
- dispatch-flat
- deny

Miri can't run here (nightly can't be downloaded). The CI `miri` job passed
on d7cbdb0 (run 52637123186), and again on 225df4a, the last
`ferrojs-core` change (run 52639998809, every CI job green).

Independent review: two rounds on fresh subagents. Round 1 found two minor
issues: a barrier flag not tied to the barrier, and the SATB caveat. It also
found nits. All were fixed. Round 2 found nothing serious, and its doc nits
were applied.
