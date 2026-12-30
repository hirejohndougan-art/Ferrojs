Status: HELD

# side-scaling-traps: nine more scaling workloads; shift/unshift is quadratic

Branch `hold/side-scaling-traps`, from `origin/main` at 0ee91f9
(2026-12-29). A side task (step 3b): all 17 Phase 1 lane tasks were
already HELD.

## What was built

Nine new `_n`/`_2n` pairs in `crates/ferrojs-bench/benches/scaling.rs`
(task 1.16's linear-scaling check, D-066), for paths in main's code that
the 17 existing workloads did not reach:

| Workload | What it covers | 2N/N |
| --- | --- | --- |
| `generator_iter` | a generator resumed `n` times by `next()`, and spread | 2.00x |
| `class_instances` | `n` derived-class instances: field, getter, method, `super()`, `instanceof` | 2.00x |
| `string_builders` | `repeat`, `padStart`, `padEnd`, `concat(...n pieces)`, `indexOf`/`lastIndexOf`/`includes` | 1.99x |
| `template_build` | a string grown through a template literal, then read by index | 1.98x |
| `array_search` | `toString`, `indexOf`, `lastIndexOf`, `findIndex`, `some`, `every` | 1.97x |
| `arguments_apply` | `n` arguments by `apply` and spread call, read through `arguments`; `Math.max`/`min` | 1.98x |
| `rest_patterns` | array rest element and object rest property over `n` | 1.99x |
| `array_moves` | `splice` at the end ×2n, `fill`, `reverse`, one `unshift(...n)`, one front `splice` | 2.00x |
| `shift_unshift` | a front queue: `n` × `unshift`, then `shift` until empty | **3.41x** |

Every source was run on FerroJS and on Node 22 at two sizes before it
went in; the results match (for example `array_moves` 1000 → 502499,
`string_builders` 1000 → 7000).

## Finding: `shift`/`unshift` in a loop is quadratic

`shift_unshift` grows 3.41x from N to 2N under Callgrind; timed with the
CLI it takes 0.22 s, 0.83 s and 3.25 s at 4,000, 8,000 and 16,000
elements (Node: a few ms). Each call moves every element as the spec
says (§23.1.3.27 steps 5-6, §23.1.3.37 step 4b). `move_in_store` already
takes the dense fast path (`elements::move_dense`), but that still copies
one element at a time with a write barrier on each (about 12 ns per move),
and n calls of O(n) work are O(n²) whatever the constant.

It is listed in `conformance/scaling-known.txt`, so the gate passes and
will fail once the path becomes linear (the line must then be removed).
I did not fix it in this run: the real fix is either a start offset in
the dense element store, so `shift` is O(1) amortized (as V8 does with
left-trimming), or a bulk move with one barrier per call (which only
lowers the constant). Both change the element-store layout or how the
GC barrier is used. They need a decision entry, and the decision numbers
this run may use (D-125 to D-139) are all taken on hold/ branches. A
future task should pick one. The store offset is the one that makes
`scaling/scaling/run.shift_unshift` linear. Check with the Critic first
whether it touches D-022/D-023 (GC design, reserved for John by D-062).

## What it builds on

D-015 (instruction-count benchmarks), D-062 and D-066 (scaling check and
its known list), task 1.16. No new decision.

## Gate (2026-12-29, this sandbox)

- `cargo fmt --all --check`: ok
- `cargo clippy --all-targets -- -D warnings`: ok
- `cargo test --release`: ok (474 passed, 0 failed)
- Test262: **36,473 passing**, 0 newly passing, 0 regressions
- Differential: node vs node 170/170 match; ferrojs 139 match, 0 differ,
  12 pending, 19 skipped
- `tools/fuzz.sh smoke`: ok, no artifacts
- `tools/bench.sh check --write`: 110 benchmarks, 0 slower than 3%;
  scaling: every pair linear except the listed `shift_unshift`. The
  baseline also picked up pairs that main's baseline lacked (main's was
  stale; `hold/side-bench-baseline` touches the same file, so the
  combining run should re-measure rather than merge the two by hand).
- `tools/dispatch-flat.sh`: ok
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged
- `tools/deny.sh`: advisories, bans, licenses, sources ok

The change is benchmark sources and the known list only (no
`ferrojs-core`, no `unsafe`, no GC or JIT code), so step 10's
independent review does not apply.
