Status: HELD

# Side task: `gc_heap` fuzz target

Branch: `hold/side-heap-fuzz` (from `origin/main` at 073fc6a). Built by a
scheduled autopilot run on 2026-12-22/23 under John's merge hold; not merged.

## What was built

- `fuzz/fuzz_targets/gc_heap.rs`: a libFuzzer target that drives the cell
  allocator and mark-sweep collector of `ferrojs-core` (`Heap` over a
  24-chunk `Cage`) directly, with a random sequence of small allocations
  (every size class), large allocations (multi-chunk runs, up to about
  three chunks), reference stores between cells, root changes, payload
  rewrites, collections (optionally with a null root) and verifier runs.
  Every cell is also kept in a plain Rust model, and the target checks:
  - each allocation is 8-byte aligned, above the null region, reads as
    zero, does not overlap any cell still in the model, and gets the slot
    size its size class (or rounding, for large cells) predicts;
  - `allocated_bytes` equals the model's slot-size total after every op;
  - after each collection exactly the cells reachable from the roots are
    live, with header, references and payload unchanged (large cells
    sampled at a stride); every other cell is no longer live (small ones
    carry `FREED_KIND`); `live_bytes` / `freed_bytes` match the model;
  - a final unrooted collection frees everything and the verifier passes.
  The heap verifier is always on (every write is also checked to land in
  one live cell); the input picks poisoning. Out-of-memory skips the
  allocation; any other failure is a bug.
- `fuzz/Cargo.toml` / `fuzz/Cargo.lock`: the target and a path dependency
  on `ferrojs-core` (already in the graph through `ferrojs`; no new
  crates.io crates). `hold/side-rope-fuzz` adds the same dependency line,
  so combining the two needs a trivial merge in those two files.
- `fuzz/README.md`: a row for the target.

Checked that the model has teeth: with the tracer changed to skip slot 0,
the target failed within 556 inputs ("cell 3 ... is not live").

## What it builds on

Tasks 1.3a/1.3b (heap, collector, D-022/D-023/D-027/D-028) and the fuzz
setup of D-014. It touches only `fuzz/`; no engine code changed, so no
decision entry was needed and the step-10 review does not apply
(`ferrojs-core` unchanged).

## Gate

All steps passed on this branch:
- fmt, clippy (`-D warnings`), `cargo test --release`: pass.
- Test262: 12313 passing, 0 regressions, 0 new (baseline unchanged).
- Differential: node vs node 17/17 match; ferrojs vs node 2 match,
  0 differ, 1 pending, 14 skipped.
- Fuzz smoke: all 6 targets clean (gc_heap: 36k inputs in 10 s); a
  separate 120 s run of gc_heap: 142k inputs, no crash.
- Bench: 27 benchmarks, none slower than 3%. The run rewrote a few
  interpreter counts by at most ±0.02% (noise; this branch changes no
  engine code); that rewrite was not committed, to keep the baseline file
  free of conflicts with the lane branches.
- Dispatch-flat: pass. Miri: skipped locally (no nightly), allowed since
  `ferrojs-core` is unchanged. cargo-deny: pass.
