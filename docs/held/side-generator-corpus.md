Status: HELD

# Side task: generator corpus (and names for computed object literal keys)

Branch `hold/side-generator-corpus`, built from `origin/main` at 0631f4e
on 2026-12-27 by a scheduled autopilot run (merge hold in force). All 17
lane tasks were already HELD, so this run took a side task (step 3b).

## What was built

- `tests/diff/generators/`, three differential files, all matching Node:
  - `states.js`: next/return/throw in every generator state (return and
    throw before the first next skip `finally`; completed generators;
    the dropped first `next` argument; re-entrant next/return/throw are
    TypeErrors; an escaping exception completes the generator; `yield`
    inside `finally` during `return()`; `return` in `finally` overriding;
    caught `throw()` that keeps yielding; `catch` without `finally` is
    skipped by `return()`).
  - `delegation.js`: `yield*` forwarding of next/throw/return through
    generators and through a traced hand-written iterator (exact protocol
    order; missing `throw` closes then TypeError; missing `return`;
    non-object results; non-iterable operand), arrays with holes, and a
    recursive tree walk.
  - `forms.js`: generator methods in object literals and classes (static,
    computed, symbol-named), names/lengths/prototypes, named and anonymous
    expressions, `this` binding, `arguments`, default parameters (run at
    call time, throwing defaults throw from the call), closures, independent
    instances, `yield` precedence (`yield yield x`, empty `yield`, comma),
    spread/destructuring, the %GeneratorPrototype% chain, a non-object
    `fn.prototype`, and next/return/throw on non-generators.
  - No `for-of` (main can't run it yet) and no `yield*` over strings
    (string iterators are Phase 2, already pending via
    `builtins/string-iterator.js` on `hold/side-iterator-corpus`).
- **Bug fix found by `forms.js`:** object literal members under a computed
  key had name `""`. Methods, generator/async methods, getters and setters
  ("get k"/"set k"), and anonymous functions, arrows and classes now get
  the key's name at run time (SetFunctionName, §10.2.9) via the existing
  `DefineMethod` op (`KIND_NAME_FROM_KEY`), with a new `kind & 8` flag that
  keeps object-literal accessors enumerable. Classes are only named when
  their static elements are methods/accessors under literal keys other than
  `name` (static fields/blocks run before the spec names a class and can see
  or replace the name, so those stay unnamed, as before). Note the spec, not
  V8, decides `{ [k]: class { static name() {} } }` (the method wins).
  Files: `ferrojs-compiler/src/codegen.rs` (object_literal,
  `computed_value_takes_key_name`), `codegen/class.rs` (kind constants made
  `pub(super)`, `KIND_ENUMERABLE`), `ferrojs-vm/src/interp/class.rs`,
  `ferrojs-bytecode/src/ops.rs` (doc comment). Tests in
  `crates/ferrojs/tests/function_names.rs`
  (`computed_object_literal_keys_name_functions`, with and without GC
  stress).

## Builds on

`origin/main` at 0631f4e only. Combining note: `hold/side-conversions-corpus`
edits the same two computed-key spots in `object_literal` (adds
`self.asm.to_property_key(k, k)` after each `self.expr_to(key, k)`). Keep
both changes: its ToPropertyKey line, then this branch's
`property_value` + `define_method`/`define_keyed` choice. Its comment "left
\"\" for now" goes away.

## Gate

All passed on the branch: fmt, clippy `-D warnings`, `cargo test --release`
(0 failures), Test262 36,333 passing (0 new, 0 regressions; baseline
unchanged), diff corpus node-vs-node 67/67 and FerroJS 58 match, 0 differ,
4 pending, 5 skipped, fuzz smoke 16 targets clean, bench check 54
benchmarks 0 slower (baseline only moved by noise, so not committed),
dispatch-flat ok, Miri skipped (ferrojs-core unchanged), cargo-deny ok.

Independent review: round 1 found one regression (a class under a computed
key was renamed after its static blocks ran); fixed in the second commit.
Round 2 (fresh reviewer) found nothing serious.

Decisions: none (D-125 to D-139 are all used by other hold/ branches; none
was needed).

## Seen but not fixed (pre-existing, for a later task)

- Computed key ToPropertyKey runs after the value (fixed on
  `hold/side-conversions-corpus`).
- Accessors on array-index keys (`{ get 0() {} }`) end in "Uncaught
  undefined" (D-040 refuses index accessors) — and that error has no value.
- `String.prototype[Symbol.iterator]` access throws `undefined` instead of
  existing (Phase 2 string iterators).
- Reviewer saw: creating many fresh symbols as property keys
  (`{[Symbol()]: 1}` in a loop) runs out of memory, and literals with many
  distinct computed string keys (`{['g' + i]: 1}`, 200k iterations) are
  very slow. Both on the old `define_keyed` path too.
