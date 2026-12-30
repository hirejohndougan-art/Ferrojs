Status: HELD

# side-heap-size: a 256 MiB embedding default, the whole 4 GiB cage for the CLI

Branch `hold/side-heap-size`, from `origin/main` at 0ee91f9 (the D-140
merge). Built on 2026-12-30 by a scheduled run under the merge hold. That run
first left this branch STUCK with a question. D-062 leaves heap design to
John, and the question was whether to change the default heap size. John
answered in his own chat the same day: "Take your recommendations moving
forward". This is the option the run recommended.

## Why

The engine's default heap was 16 MiB (`VmOptions::default()`: 64 chunks of
256 KiB, from 1.9). D-002 says 4 GB by default. At 16 MiB, ordinary scripts
ran out of memory early:

| Script | Largest N that ran at 16 MiB |
| --- | --- |
| `a.push(i)` N times | ~516,000 |
| `o["k"+i] = i` N times (one object) | ~130,000 |
| `s += "x"` N times | ~845,000 |
| `a.push({v: i})` N times | ~224,000 |

Node runs each of these at 1,000,000. The cage reserves address space
`PROT_NONE`/`MAP_NORESERVE` and commits 256 KiB chunks only as they are
used (D-022, D-027). The GC paces on live bytes
(`threshold = max(MIN_GC_THRESHOLD, live_bytes)`). So a larger limit costs
only what a script actually keeps alive.

## What was built

- **Embedding API (`crates/ferrojs`).** New `DEFAULT_HEAP_SIZE` (256 MiB) is
  `Options::default().heap_size`. New `MAX_HEAP_SIZE` (4 GiB, the cage
  limit). `Engine::with_options` now rounds `heap_size` up to whole 256 KiB
  chunks, as its doc comment always said. Before, a size that wasn't a whole
  number of chunks was refused.
- **CLI (`crates/ferrojs-cli`).** The default is the whole 4 GiB cage. A
  new leading `--heap-size <size>` flag takes bytes, or `K`/`M`/`G` (binary
  units), at most `4G`. A bad value exits with status 2 and an error message.
- **Test262 and the differential runner (`crates/ferrojs-test262`).** Both
  pin a 16 MiB heap (`TEST_HEAP_SIZE`), the size the baseline was recorded
  with. A test that allocates without end still fails fast, and parallel
  workers stay small.
- **Unchanged.** `VmOptions::default()` (internal: the VM's own tests and
  the benchmarks) and every fuzz target, which pass their own sizes.
  Nothing in `ferrojs-core` changed.
- **Tests.**
  - `crates/ferrojs/tests/heap_size.rs`: the default holds 1M array
    elements plus 200k named properties; 16 MiB gives `OutOfMemory`; sizes
    round up; sizes over 4 GiB are refused.
  - CLI tests: the same script succeeds by default and fails with
    `--heap-size 16M`; bad flag values exit 2.
  - A unit test for the size parser.

## Not done, for later

- **The heap never gives committed chunks back** (`ferrojs-core` has no
  decommit). After a script peaks at 2 GiB, the process keeps that memory
  until it exits. That's fine for the CLI. A long-running embedder will want
  chunks given back after a collection. That is GC work, and D-062 leaves it
  to John.
- **Named properties are expensive.** One object with 130k named properties
  filled 16 MiB, which is far more per property than an element costs. The
  bigger heap hides this rather than fixing it. It's worth measuring as its
  own task.
- **No scaling benchmark at 1M.** The Valgrind instruction-count benchmarks
  would take minutes at that size. The two 1M tests above guard the limit
  instead.

## Decision

This needs a decision entry. Every number this run may use (D-125 to D-139) is
already taken on a `hold/` branch. The entry should say: "Default heap sizes:
256 MiB for the embedding API, the whole 4 GiB cage for the CLI with
`--heap-size`, a pinned 16 MiB for Test262 and differential runs. Accepted
(John, 2026-12-30)". It gets the next free number when the hold lifts.

## Gate

Full gate passed on 2026-12-30:

- `cargo fmt --check`, `clippy -D warnings`, `cargo test --release`: all pass.
- Test262: 36,473 passing runs before, 0 newly passing, 0 regressions. The
  runner pins 16 MiB, the same heap the baseline was recorded with.
- Differential: node vs node 170/170 match. FerroJS: 139 match, 0 differ,
  12 pending, 19 skipped, the same as `main`.
- Fuzz smoke: no crashes. Benchmarks: 92 benchmarks, none more than 3%
  slower; new counts written to `conformance/bench-baseline.txt`, as the
  gate does. `dispatch-flat`: pass.
- Miri: skipped, because `ferrojs-core` is unchanged and there is no nightly
  here. `cargo-deny`: advisories, bans, licenses and sources all ok.
- No independent review: the change touches no `ferrojs-core`, `unsafe`, GC
  or JIT code (AUTOPILOT.md step 10).
