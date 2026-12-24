Status: HELD

# Side task: `object_model` fuzz target

Branch: `hold/side-object-fuzz` (from `origin/main` at 073fc6a). Built by a
scheduled autopilot run on 2026-12-23 under John's merge hold; not merged.
Every lane task was HELD or STUCK when this run started, so it took a side
task (prompt step 3b).

## What was built

- `fuzz/fuzz_targets/object_model.rs`: a libFuzzer target that drives
  `ferrojs-vm`'s ordinary objects directly, on a real heap with the heap
  verifier always on, collections at random points and (one input in
  eight) a collection before every allocation. The input is decoded into
  up to 400 operations on up to 8 objects (plain objects with 0, 1, 4 or
  300 inline slots, and arrays) with prototype chains:
  `object::get`, `set`, `define_property` with partial data, accessor and
  generic descriptors, `delete`, `prevent_extensions`, a bulk `set` of up
  to 168 keys (past `MAX_SHARED_PROPERTIES`, so objects go to dictionary
  mode and key tables and dictionaries grow), and `elements::get`, `set`,
  `delete`, `set_length` with indices small, near a dense store's edge,
  far (turning the store sparse) and at `MAX_INDEX` / `u32::MAX`.
  Every result is checked against a plain Rust model written from the
  spec (OrdinaryGet, OrdinarySet, ValidateAndApplyPropertyDescriptor,
  OrdinaryDelete, element get/set, ArraySetLength for plain lengths).
  After each collection and at the end, every object's own keys (in
  order), attributes, values, getters and setters, extensibility,
  prototype, array length and elements must match the model.
  Values are small integers, NaN, -0, objects, heap strings (two cells per
  text, so SameValue must compare contents) and fresh strings allocated in
  an inner scope for one store, so only the heap keeps them alive.
- `fuzz/Cargo.toml` / `fuzz/Cargo.lock`: the target and path dependencies
  on `ferrojs-core` and `ferrojs-vm` (both already in the graph through
  `ferrojs`; no new crates.io crates). `hold/side-heap-fuzz` and
  `hold/side-rope-fuzz` add the same `ferrojs-core` line, so combining
  needs a trivial merge in those two files and `fuzz/README.md`.
- `fuzz/README.md`: a row for the target.

The model has teeth. Three deliberate bugs, each reverted after:
- `object::set` ignoring non-extensibility: caught after 70 inputs;
- sparse `elements::delete` not moving the last entry's index into slot 0:
  caught within 120 s ("element keys of object 0");
- the tracer skipping an accessor pair's setter: caught within 120 s
  (a fresh string freed while still referenced). Before fresh strings
  were added this one went unnoticed, which is why they exist.

It uses only APIs that the lane branches leave unchanged (they add
functions to `object.rs` and `elements.rs` but change no signature this
target calls), so it should build on `hold/combined` too.

## What it builds on

Tasks 1.8a–1.8d (objects, shapes, dictionary mode, elements, accessors;
D-038, D-039, D-040, D-055) and the fuzz setup of D-014. It touches only
`fuzz/` and this file; no engine code changed, so no decision entry was
needed and the step-10 review does not apply (`ferrojs-core` unchanged).

## Gate

All steps passed on this branch:
- fmt, clippy (`-D warnings`), `cargo test --release`: pass.
- Test262: 12313 passing, 0 regressions, 0 new (baseline unchanged).
- Differential: node vs node 17/17 match; ferrojs vs node 2 match,
  0 differ, 1 pending, 14 skipped.
- Fuzz smoke: all 6 targets clean (object_model: 10k inputs in 10 s); a
  separate 600 s run of object_model: 166k inputs, 1204 corpus units, no
  crash.
- Bench: 27 benchmarks, none slower than 3%. The rewrite moved a few
  counts by at most ±0.05% (noise; no engine code changed) and was not
  committed, to keep the baseline file free of conflicts with the lanes.
- Dispatch-flat: pass. Miri: skipped locally (no nightly), allowed since
  `ferrojs-core` is unchanged. cargo-deny: pass.
