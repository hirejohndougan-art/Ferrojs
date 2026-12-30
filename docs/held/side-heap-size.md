Status: STUCK

# side-heap-size: the default heap is 16 MiB, so mid-sized scripts run out of memory

Branch `hold/side-heap-size`, from `origin/main` at 0ee91f9 (the D-140
merge). Scheduled autopilot run of 2026-12-30 07:12 UTC, under the merge hold.
This is a side task (prompt step 3b). All 17 Phase 1 lane tasks were HELD and
no lane branch had stopped. This run built nothing: it found a question that
D-062 leaves to John (heap design), so it stops here (prompt step 5).

## What was found

The run looked for linear-scaling traps that the existing scaling benchmarks
(main's, plus `hold/side-scaling-traps` and `hold/side-scaling-more`) do not
cover. It timed 19 small workloads with the release `ferrojs` CLI at N and 2N:
symbol keys, `defineProperty`/`delete`, delete-and-re-add, a 50-deep prototype
chain, deep `JSON` round trips, `Object.freeze` and `isFrozen`, `Object.keys`,
`entries` and `values` on arrays, `split("")`/`join`, `sort`, bound calls,
`in`, string `<`, `concat`/`slice`/`includes`/`join`, `try`/`finally`,
getters, and numeric-string keys. Every one scaled linearly (1.6x–2.3x per
doubling, and linear again out to 320,000 for the two that came out above
2.0x). `for-in` and `for-of` are not on `main` yet.

What it did turn up: the scripts run out of memory well before any engine
limit. These are the largest sizes that still run, found by bisection, on
`main` with the CLI's default options:

| Script | Largest N that runs |
| --- | --- |
| `a.push(i)` N times (a dense array of small integers) | ~516,000 |
| `new Array(N)`, then filled | ~516,000 |
| `o["k"+i] = i` N times (one object, N named properties) | ~130,000 |
| `s += "x"` N times | ~845,000 |
| `a.push({v: i})` N times | ~224,000 |

Node runs each of these at 1,000,000 and well beyond. The cause is the default
heap size, not a leak. `VmOptions::default()` in `crates/ferrojs-vm/src/lib.rs`
sets `heap_size: 64 * CHUNK_SIZE`, which is 16 MiB. `ferrojs::Options` and the
CLI inherit it. That value came in with 1.9 (commit 42bed3e). D-002 says "each
engine instance reserves one heap region (4 GB by default)", and the cage code
(D-022, D-027) reserves address space with `PROT_NONE`/`MAP_NORESERVE` and
commits 256 KiB chunks only as they are used. The GC paces itself on live
bytes (`threshold = max(MIN_GC_THRESHOLD, live_bytes)` in
`ferrojs-core/src/heap.rs`). So a larger default should cost only the memory a
script actually keeps live. A dense array of 516k values is about 4 MiB, but
growing it needs the old and the new store at once, plus everything else
live, so it hits the 16 MiB ceiling.

Named properties run out the soonest (130k). A dictionary-mode object costs
far more per property than an element does. That is worth measuring on its
own once the ceiling is higher.

## Question for John (D-062: heap design is yours)

Should the default heap size change, and to what? The options this run sees:

1. **Leave 16 MiB.** It is safe for embedders and fuzzing, and catches runaway
   allocation fast. Ordinary scripts with half a million elements fail with
   "out of memory".
2. **Use D-002's own default, the full 4 GB cage, for the engine and CLI.** The
   address space is only reserved and chunks commit on demand, and GC pacing
   is already proportional to live bytes. Tests, fuzz targets and Miri keep
   passing their own small `heap_size`. The risk is a script that genuinely
   keeps gigabytes live using that much memory before it fails.
3. **A middle default (for example 256 MiB or 1 GiB)**, with a CLI flag
   (`--heap-size`) to go up to the cage limit.

Whichever you choose, the change is small: one constant in `VmOptions`, the
`Options` doc comment, perhaps a CLI flag, and a scaling benchmark at a size
above today's ceiling so the limit can't creep back. Every decision number this
run may use (D-125 to D-139) is already taken on a `hold/` branch, so the
choice also needs a new number when the hold lifts.

## Gate

Not run: this branch changes only this file (no code). `main` at 0ee91f9 is
unchanged here, so its gate and its Test262 baseline apply as they are.
