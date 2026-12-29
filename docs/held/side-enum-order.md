Status: HELD

# Side task: property enumeration order corpus

Branch `hold/side-enum-order`, based on `origin/main` at 0631f4e (the
recorded merge of the held Phase 1 work, D-135). Tests only: no engine
code changed. No new decision (no D-number used).

## What was built

Two new files under `tests/diff/objects/` (D-013 corpus), checked against
Node 22:

- `enumeration-order.js` (matches Node, line for line): array-index keys
  first and ascending whatever order they were added in, then string keys
  in creation order, then symbols; strings that look numeric but aren't
  canonical array indices (`01`, `-1`, `1.5`, `4294967295`, `' 3'`) keep
  creation order, while `4294967294` counts as an index; delete and re-add
  moves a key to the end, while a value change or a `defineProperty`
  redefinition keeps its place; symbols skipped by `keys` and JSON but
  listed by `getOwnPropertySymbols`; non-enumerable keys in place in
  `getOwnPropertyNames`; arrays with holes and extra keys (`length` in
  place); `Object.assign`, object rest and `JSON.parse` keep the order, and
  `JSON.stringify` with a replacer array follows the replacer; getters read
  in key order by `Object.assign`; `String` wrappers; class static members;
  non-enumerable class-prototype methods; 42 keys with deletes, past any
  small-object threshold. Every way of listing keys (`keys`, `entries`,
  `values`, `getOwnPropertyNames`, JSON) is checked against the others.
- `for-in-order.js`: the same order through `for-in`, plus prototype-chain
  walking with shadowing (including a non-enumerable own key hiding an
  enumerable inherited one), boxed primitives, `null`/`undefined` (zero
  iterations), deleting a key not yet visited, string keys for indices,
  `var`/`let`/member targets, `break`/`continue`, per-iteration `let`
  bindings, and the object expression evaluated once. FerroJS reports
  `for-in` as unsupported, so jsdiff counts the file as **skipped** (not
  listed in `pending.txt`); it starts being checked the moment `for-in`
  compiles, and fails the gate if the order is wrong.

## Gaps found (for John / the next roadmap pass)

None are regressions; all fail as "not supported", not with wrong output.

1. **`for-in` is not on the roadmap at all.** `codegen.rs` reports
   `ForInStatement` as unsupported and no task in `docs/ROADMAP.md`
   covers it. It is core ES5 and Test262's `language/statements/for-in`
   depends on it. Suggest a Phase 1 task.
2. **Object spread (`{ ...o }`) is not on the roadmap.** 1.12b did spread
   in calls and array literals only; object literals still report
   "spread in object literals" unsupported.
3. **Accessors under array-index keys** (`{ get 1() {} }`,
   `Object.defineProperty(o, '1', { get })`, `static get 3()`) end the
   script with "Uncaught undefined" (the "not yet" fail path in
   `builtins/props.rs`). This is the known gap in D-055 and D-071, but it
   has no roadmap task either, and the uncaught `undefined` is a confusing
   way to report it.

## Gate

All steps pass on the branch (2026-12-24):

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --release`: pass.
- Test262: **36,333 passing**, 0 newly passing, 0 regressions (test262 at
  2e58f87d).
- jsdiff `--engine node`: 66 files, 66 match. `--engine ferrojs`: 56 match,
  0 differ, 4 pending (already listed), 6 skipped (including the new
  `for-in-order.js`).
- `tools/fuzz.sh smoke`: no crashes.
- `tools/bench.sh check --write`: 54 benchmarks, none slower than 3% (the
  rewritten baseline differed by a few instructions of noise only and was
  not committed, since no engine code changed).
- `tools/dispatch-flat.sh`: pass. `tools/miri.sh`: skipped, `ferrojs-core`
  unchanged (no nightly here). `tools/deny.sh`: advisories, bans,
  licenses, sources ok.

No independent review: tests only, nothing on the step 10 list.
