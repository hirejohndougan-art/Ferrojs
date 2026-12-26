Status: HELD

# Side task: faster Object.keys / values / entries / assign (`hold/side-reflect-speed`)

Run of 2026-12-26 13:12 UTC (scheduled autopilot, merge hold). Every lane
task (1.12b–g, 1.13a–i, 1.14, 1.15) was already HELD and no lane branch had
stopped, so this run took a small speed fix for code on `main` (step 3b).
D-136 (`hold/side-builtins-bench`) measured `object_reflect` as the most
expensive built-in per call after global name reads; the global-read fix
is left alone because `hold/side-global-corpus` rewrites the same code.

## What was built

Callgrind on a script calling `Object.keys`, `values`, `entries` and
`assign({}, o)` 200 times on a 16-property object: 123.8M -> 90.9M
instructions for the whole run (-27%); `enumerable_own` 67.4M -> 37.7M
(-44%).

- `crates/ferrojs-vm/src/builtins/props.rs`, `create_array`: the array is
  made with room for every value (`elements::new_array_with`) and each
  value is written with `elements::append_in_place`; the old per-element
  `define_property` path stays as the fallback. Before, every element
  regrew the store. Used by every built-in that returns a small array
  (`entries` pairs among them).
- `crates/ferrojs-vm/src/builtins/objects.rs`:
  - `enumerable_own` (`Object.keys`/`values`/`entries`) takes the own
    keys first, makes the result array with room for every candidate
    and appends in place (`append`, which falls back to
    CreateDataPropertyOrThrow). `keys_array` (`getOwnPropertyNames`)
    presizes the same way. The array is made after the key list instead
    of before it: nothing observable lies between (§20.1.2.18 /
    EnumerableOwnProperties §7.3.23 step 2 creates only a List).
  - New `own_get`: right after `[[GetOwnProperty]]` returned an own data
    descriptor, with no script run in between, Get's result is that
    descriptor's value (OrdinaryGet §10.1.8.1 steps 1-3), so
    `enumerable_own` and `Object.assign` no longer look each property up
    twice. Accessors take the full `[[Get]]` (the getter runs with the
    object as receiver), and so does `Object.prototype` itself, whose
    `[[Get]]` first checks for built-ins that don't exist yet.
  - `enumerable_own` keeps the object from ToObject on the temporaries
    (a primitive's wrapper was reachable from nothing while the result
    array was allocated).
- `crates/ferrojs/tests/object_reflect.rs`: 8 tests, each case run with
  and without GC stress: key order, non-enumerable and symbol keys,
  40-property objects with fresh string values, results as ordinary
  extensible arrays, an inherited read-only `Array.prototype[0]`, getters
  that delete, add, hide or redefine later keys, a throwing getter,
  primitives and wrappers, arrays with holes, mapped `arguments`,
  `assign` with getters/setters, string sources and a frozen target,
  and `Object.prototype` as the argument. All of them also pass on
  `main` before the change.
- `conformance/bench-baseline.txt`: rewritten by the gate (all changes
  within noise; no benchmark on `main` calls these built-ins in a loop —
  the `object_reflect` benchmark is on `hold/side-builtins-bench`).

No decision entry: the change keeps behavior the same and fixes no design.

## What it builds on

`main` at 0631f4e (the merged Phase 1 work, D-135). Only
`crates/ferrojs-vm/src/builtins/objects.rs`,
`crates/ferrojs-vm/src/builtins/props.rs` (`create_array` only), the new
test file and the bench baseline change; `ferrojs-core` is unchanged.
`hold/side-array-corpus` also edits `props.rs`, in `define_array_length`,
which this branch doesn't touch.

## Gate (2026-12-26, on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`: pass
- `cargo test --release`: pass
- Test262: 36333 passing, 0 newly passing, 0 regressions
- jsdiff: node vs node 64/64 match; ferrojs 55 match, 0 differ, 4 pending, 5 skipped
- `tools/fuzz.sh smoke`: pass (16 targets)
- `tools/bench.sh check --write`: 54 benchmarks, 0 slower than 3%
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged
- `tools/deny.sh`: advisories, bans, licenses, sources ok
- Independent review: not required (no `ferrojs-core`, `unsafe`, GC or
  JIT code; AUTOPILOT.md step 10). The GC-stress runs of the new tests
  cover the rooting of the new paths.

## Seen while measuring (not changed)

- `props::set` on a fresh target costs about 7,000 instructions per new
  property in `Object.assign`: two `get_own_property` calls and an
  `unfinished` check (which copies the key's units into a `Vec`) when the
  lookup reaches `Object.prototype`. A cheaper `unfinished` test would
  help every property add through `set`.
- `shape::lookup` still averages about 3.6 probes per hit on these
  16-property shapes (D-131's hash).
