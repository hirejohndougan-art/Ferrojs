Status: HELD

# side-global-corpus: global bindings read accessors and the prototype chain

Side task (autopilot step 3b), branch `hold/side-global-corpus`, started
from `origin/main` at 0631f4e (after the Phase 1 merge, D-135). Not
merged: John's merge hold. Run of 2026-12-25 15:12 UTC.

## What was built
- A differential corpus file for the global object,
  `tests/diff/globals/global-object.js` (about 100 printed lines): which
  declarations become properties of `globalThis`, the attributes of the
  built-in globals, implicit globals, unresolvable references, read-only
  globals in sloppy and strict code, `this` in functions called without a
  receiver, and global accessors and inherited names.
- Writing it found a bug on main: a global name that resolves to an
  accessor of the global object (`Object.defineProperty(globalThis, 'c',
  { get })`, then `c`, `c = 1` or `typeof c`), or to a property on the
  global object's prototype chain (`typeof toString`, `hasOwnProperty(..)`,
  anything added to `Object.prototype`), failed cleanly (threw
  `undefined`) instead of running. Fixed in `crates/ferrojs-vm/src/interp.rs`
  (`rt_load_name`, `rt_store_name`, `rt_typeof_name`, new
  `global_lookup`), following ECMA-262 §9.1.1.2 (HasBinding is
  HasProperty; GetBindingValue / SetMutableBinding go through Get / Set
  with the global object as receiver) and §6.2.5.6 PutValue:
  - `LoadName` and `StoreName`/`StoreNameStrict` hand a getter or setter
    to the dispatch loop through the existing accessor protocol
    (`Detour::Call` / `Flow::Accessor`, D-059), so global accessors
    recurse as calls (deep recursion is a `RangeError`, no native
    recursion). `accessor_dst` knows the two ops; the `OpCtx` signatures
    of `rt_load_name` / `rt_store_name` now return `Access` /
    `Result<(), Detour>` (toy context adapted).
  - `typeof name` on a global accessor calls the getter from the runtime
    function with `call_value` (it has to apply `typeof` to the result),
    bounded by `MAX_NATIVE_DEPTH` like a built-in calling back.
  - Own data properties take the same path as before: loads and strict
    stores one lookup, sloppy stores go straight to OrdinarySet.
  - The old `global_unfinished` clean failure is gone: its only `true`
    case (a name on the prototype chain) now resolves. A name found on
    Object.prototype or beyond still fails cleanly where the built-ins
    will have a different one, as in `props::get`.
- New Rust tests `crates/ferrojs-vm/tests/global_bindings.rs` (12 cases,
  plain and under GC stress with the heap verifier): the cases above plus
  the ones where Node's `vm` global object (what jsdiff runs) differs from
  the spec, so they can't be in the corpus: a global getter's or setter's
  `this` is the global object; strict assignment to a getter-only global
  is a TypeError; an inherited setter creates no own property; `var`
  makes a non-configurable property. One case (strict assignment to a
  name only on Object.prototype creates an own property) follows the spec
  where V8 in its main realm throws a ReferenceError; the corpus has it
  because Node's vm agrees with the spec there.
- `builtin_object.rs`: `typeof toString` and `toString()` moved from the
  "fails cleanly" list to a positive check (Node.js: `"function"`,
  `"[object Undefined]"`).

## Builds on
- 1.7c globals (D-050), 1.8e accessors (D-059, whose known gap for
  `LoadName` / `StoreName` / `typeof name` this closes), 1.13a/1.13d
  globals and `Object.defineProperty`, 1.14 `call_value` (D-111).

## Decision (needs a number)
The run prompt allots D-125 to D-139 to held work, and every one of them
is already used on a `hold/` branch (D-136 to D-139 by the side branches
builtins-bench, call-speed, numfmt-corpus and grow-speed), so this
decision is written here unnumbered, for whoever merges it to number and
add to `docs/DECISIONS.md` (and to update D-059's "Known gaps"):

- **Global accessors and inherited global names (autopilot,
  2026-12-25).** Global identifier references resolve through the global
  object's prototype chain and call accessors, per §9.1.1.2. `LoadName`
  and `StoreName` use D-059's protocol (pending call, `Flow::Accessor`,
  `accessor_dst` gives `LoadName`'s `dst`, stores discard). `TypeofName`
  calls the getter re-entrantly with `call_value` (bounded by
  `MAX_NATIVE_DEPTH`, 300 levels): an exception to D-059's rejection of
  re-entry, taken because the result needs `typeof` applied and a global
  getter read by `typeof` is rare. **Rejected:** a separate
  `Flow`-level post-step for `typeof` (a data-carrying `Flow` or a second
  instruction, D-059's reasons); compiling `typeof name` to `LoadName` +
  `Typeof` (loses the unresolvable → `"undefined"` rule). **Known gaps
  (already there before):** a reference is resolved at the store, not
  before the right-hand side runs (strict `y = (globalThis.y = 1, 2)`
  succeeds; the spec throws); Annex B names on Object.prototype that
  don't exist yet (`__defineGetter__`) give `undefined` rather than a
  clean failure.

## Review
Independent review (step 10; the change re-enters script code from the
interpreter), two rounds by fresh Opus 5.5 reviewers. Round 1: nothing
serious; a minor finding that re-entering through `call_value` for loads
and stores contradicted D-059 (deep global-getter recursion stopped at
300 levels) — fixed by moving loads and stores onto the accessor
protocol, with a recursion test. Round 2: nothing serious; a minor
finding that sloppy stores did an extra lookup — fixed; the doc comment
nit fixed; the decision is recorded above.

## Gate (2026-12-25, this branch)
- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --release`: pass.
- Test262: **36353 passing** (36333 before, **20 newly passing**, 0
  regressions), written to the baseline: compound assignment,
  increment/decrement and `typeof` tests that use a global accessor
  (`language/expressions/compound-assignment/...calls-putvalue-lref--v--*`,
  `.../typeof/get-value.js`), and two SpiderMonkey staging tests.
- Differential: node vs node 65/65 match; ferrojs 56 match (the new file
  included), 0 differ, 4 pending, 5 skipped.
- `tools/fuzz.sh smoke`: no crash.
- `tools/bench.sh check --write`: 54 benchmarks, 0 slower than 3%; counts
  written to the baseline (all within Valgrind noise).
- `tools/dispatch-flat.sh`: pass.
- `tools/miri.sh`: skipped, ferrojs-core unchanged (no CI Miri run
  needed).
- `tools/deny.sh`: advisories, bans, licenses, sources ok.
