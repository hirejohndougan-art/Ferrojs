Status: HELD

# side-species-corpus: differential corpus for ArraySpeciesCreate

Branch `hold/side-species-corpus`, from `main` at 0ee91f9 (2026-12-29).
Run 2026-12-30 05:12 UTC, session
https://claude.ai/code/session_01WEtEBrhCP4u8EWHCq3KJDE

## What was built

`tests/diff/arrays/species.js`: 95 checks, printed the same by FerroJS and
Node. No corpus file mentioned `Symbol.species` before. It covers
ArraySpeciesCreate (ECMA-262 10.4.2.3) and the five methods on `main` that
use it (`concat`, `filter`, `map`, `slice`, `splice`):

- `Symbol.species` and `Array`'s own `get [Symbol.species]` (attributes,
  name, returns its `this`);
- subclasses keep their class, and a subclass can point @@species at
  `Array`, `undefined`, `null` or another subclass;
- the `constructor` property: undefined (Array), non-objects (TypeError),
  an object with no, undefined or null @@species (Array), a plain function
  (Array, through `Function.prototype`), and @@species values that are not
  constructors (arrow, method, generator, async function, number, string:
  TypeError);
- the length each method asks for (map: len; filter and concat: 0; slice:
  the count; splice: the delete count);
- how results are filled: CreateDataPropertyOrThrow on frozen,
  non-extensible and non-configurable results, redefining a non-writable
  index, the final `length` Set of slice, splice and concat (non-writable
  length throws, a setter is called), species results longer than needed,
  and a species that returns the receiver;
- order: `constructor` then @@species before any callback; callback
  checks of map and filter come first; slice and splice convert their
  arguments first; errors thrown by either getter or the constructor
  propagate; the constructor gets `new.target` and one argument;
- receivers that aren't arrays (array-likes, primitives, `arguments`) get
  a plain Array and their `constructor` is never read.

Left out: an index on the species result that is an accessor (accessor
elements, D-071, already pending in `arguments/pending-accessor.js`), and
`flat`/`flatMap` (Phase 2 built-ins). No engine code changed; no decision
needed.

The bench step's `--write` also refreshed `conformance/bench-baseline.txt`
(toolchain rustc 1.100.1 / valgrind 3.22.0; 38 counts that main's baseline
lacked are now recorded, none slower than 3%).

## Gate (all passed on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --release`: pass
- Test262 (2e58f87d): 36473 passed of 103348 runs, 0 regressions, 0 new
- `ferrojs-diff --engine node`: 171 files, 171 match
- `ferrojs-diff --engine ferrojs`: 171 files, 140 match, 0 differ,
  12 pending, 19 skipped (species.js matches)
- `tools/fuzz.sh smoke`: 26 targets, no crash
- `tools/bench.sh check --write`: 92 benchmarks, 0 slower than 3%
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged
- `tools/deny.sh`: advisories, bans, licenses, sources ok

No independent review: the change touches no `ferrojs-core`, `unsafe`,
GC or JIT code (AUTOPILOT step 10).

Note: this branch was first pushed as `hold/side-exceptions-corpus` by
mistake (same commit); deleting that name was refused, so it is a stale
duplicate of this branch's first commit and can be ignored or deleted.
