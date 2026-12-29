Status: HELD

# Side task: arguments-object differential corpus

Branch `hold/side-arguments-corpus`, from `origin/main` at 0631f4e
(2026-12-24, after the held Phase 1 work was merged there).

## What was built

Seven new files in `tests/diff/arguments/` (differential test, D-013),
checking FerroJS against Node on the arguments object of task 1.12d
(D-095) and the object built-ins that touch it (1.13a, 1.13f, 1.13g):

- `mapping.js` — the aliasing rules of mapped arguments: writes both
  ways, extra arguments, elements added past argc, `defineProperty`
  with a value / non-writable / non-enumerable / non-configurable,
  `freeze`, `seal`, `preventExtensions`, delete and re-add, compound and
  update operators, destructuring assignment, and `arguments` shadowed
  by a parameter, a function declaration or `var`.
- `object.js` — own property descriptors (`length`, `callee`,
  @@iterator), the strict `callee` thrower (%ThrowTypeError%: shared,
  frozen), prototype and `[object Arguments]`, own-key order, spread
  and destructuring, generic `Array.prototype` methods (slice, join,
  indexOf, map, push, reverse, sort, concat), apply, JSON, writable and
  deletable `length`/`callee`, and recursion.
- `scopes.js` — arrows, nested functions, methods, accessors,
  constructors, class bodies (strict), non-simple parameters (rest,
  patterns, defaults), `arguments` inside a default, generators, async
  functions, and objects that outlive the call.
- `pending-accessor.js` — accessor elements; listed in
  `tests/diff/pending.txt` (D-071: `defineProperty` with get/set on an
  index key still fails with the engine's unfinished-feature path,
  which user code sees as a thrown `undefined`).
- `pending-duplicates.js`, `pending-reassign.js`, `pending-syntax.js` —
  repeated parameter names, assigning to `arguments` with mapped
  parameters, and for-in / for-of / object spread: FerroJS reports
  these as unsupported, so jsdiff skips them until they compile.

No engine code changed. No bug was found in the parts FerroJS supports:
the three runnable files match Node line for line.

## Gate (2026-12-29, this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`: pass
- `cargo test --release`: pass
- Test262: 36333 passing, 0 newly passing, 0 regressions (baseline unchanged)
- jsdiff `--engine node`: 71 files, 71 match
- jsdiff `--engine ferrojs`: 71 files, 58 match, 0 differ, 5 pending, 8 skipped
- `tools/fuzz.sh smoke`: pass (16 targets)
- `tools/bench.sh check`: 54 benchmarks, none slower than 3% (only
  instruction-count noise; baseline left as is since no code changed)
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged
- `tools/deny.sh`: pass

No independent review: no `ferrojs-core`, `unsafe`, GC or JIT change.
No new decision (none needed; D-125 to D-139 are all used on hold/
branches).
