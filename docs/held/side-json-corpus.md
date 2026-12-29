Status: HELD

# Side task: JSON differential corpus (hold/side-json-corpus)

Run: 2026-12-26 01:12 UTC (scheduled, merge hold in force).

## What was built

Two new differential-test files (D-013) that go past the 49-line
`tests/diff/builtins/json.js` from task 1.13i:

- `tests/diff/builtins/json-stringify.js`: SerializeJSONProperty order
  (replacer first called with key `''` on the wrapper holder, `this` is the
  holder, toJSON before the replacer, both get string keys), toJSON on the
  prototype and non-callable toJSON, getters run once in property order,
  non-enumerable/symbol/inherited keys skipped, replacer lists (duplicates,
  numbers, Number/String wrappers, ignored values, list order, filtering
  nested objects but not arrays, empty list), replacer results (new
  objects walked, undefined drops members / gives null in arrays, wrappers
  unwrapped, functions and symbols vanish), gap clamping and wrappers,
  holes and array-likes, number forms, all 32 control characters, lone and
  paired surrogates, cycles through plain nesting / replacer / toJSON,
  error propagation from getters, toJSON and the replacer, top-level
  values, 300-deep nesting, and mutation during the walk (deleted
  siblings, shrinking arrays, root replaced by the replacer, index-key
  ordering at 2**32 - 2 / 2**32 - 1).
- `tests/diff/builtins/json-parse.js`: whitespace set (only SP, HT, CR,
  LF), number grammar accepts and rejects, every escape, `\u` surrogates,
  raw control characters rejected but DEL/U+2028 accepted, case-sensitive
  literals, duplicate keys (last value, first position), integer-key
  ordering, `__proto__` as an own property, property attributes, ToString
  of the text, the reviver walk order and holders, deletion (holes in
  arrays), sibling mutation seen by the walk, added keys not visited,
  replaced values not re-walked, reviver errors, non-callable revivers,
  the root holder's shape, and a round trip.

The files avoid features FerroJS lacks today (`for-of` at script level in
this form, lone-surrogate string literals, `Array.from`, `Date`): they use
`forEach`, `String.fromCharCode` and loops instead, so they run now.

No engine bug turned up: both files match Node line for line, and some
further probes (left out because they need `Date`) also matched. No Rust
code changed, so no independent review (AUTOPILOT step 10) was needed.

## What it builds on

`main` at 0631f4e (1.13i `JSON.parse`/`JSON.stringify`, 1.13a–e). Touches
only two new files under `tests/diff/builtins/` and this file. No decision
number used.

## Gate (on this branch, 2026-12-26)

- `cargo fmt --all --check`, `cargo clippy --all-targets -D warnings`: pass
- `cargo test --release`: pass, no failures
- Test262: 36333 passing, 0 newly passing, 0 regressions (baseline unchanged)
- jsdiff `--engine node`: 66 files, 66 match
- jsdiff `--engine ferrojs`: 66 files, 57 match, 0 differ, 4 pending, 5 skipped
- `tools/fuzz.sh smoke`: pass, no artifacts
- `tools/bench.sh check --write`: 54 benchmarks, 0 slower than 3% (the
  rewritten baseline only moved by a few instructions of noise, so it was
  not committed)
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, ferrojs-core unchanged against origin/main
- `tools/deny.sh`: advisories, bans, licenses, sources ok
