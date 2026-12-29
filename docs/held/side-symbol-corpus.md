Status: HELD

# side-symbol-corpus: Symbol corpus and computed-key function names

Branch `hold/side-symbol-corpus`, side task from the 2026-12-29 03:12 UTC
autopilot run (every lane task was already HELD).

## What was built

- `tests/diff/symbols/`, a new differential corpus (Node and FerroJS agree
  on all of it apart from one pending file):
  - `basics.js`: identity, descriptions (ToString, `undefined`, empty),
    `Symbol.for` / `Symbol.keyFor`, `new Symbol` throwing, lengths and names.
  - `keys.js`: symbols as property keys, `Object.keys` /
    `getOwnPropertyNames` / `getOwnPropertySymbols`, descriptors,
    `propertyIsEnumerable`, `delete`, `Object.assign`, symbol-keyed class
    members, function names inferred from symbol keys.
  - `coercion.js`: every implicit string or number conversion of a symbol
    throws a `TypeError`; explicit and boolean conversions; `Object(sym)`
    wrappers; thisSymbolValue; JSON skipping symbols.
  - `well-known.js`: all 13 well-known symbols and their descriptors,
    `Symbol.toPrimitive` hints and error paths, `Symbol.iterator`,
    `Symbol.toStringTag`, `Symbol.prototype[@@toPrimitive]`, the
    `description` getter.
  - `computed-names.js`: SetFunctionName for object literal members under
    computed keys (the bug fixed below).
  - `has-instance.js`: a script-defined `Symbol.hasInstance` and
    `Function.prototype[@@hasInstance]`. FerroJS can't do these yet
    (`rt_instance_of` still fails cleanly on them), so the file is listed in
    `tests/diff/pending.txt`. No roadmap task covers this yet; it needs one.
  The corpus avoids `for-of`, `for-in`, object spread and `Reflect`. They
  aren't on main yet.
- **Bug fix:** object literal members under a computed key got no `name`:
  `({ [sym]() {} })[sym].name` was `""` instead of `"[desc]"`, and string
  keys too (`({ [k]() {} })[k].name` was `""`). Getters and setters got
  `""` instead of `"get [desc]"`. The compiler now emits `DefineMethod`
  with the name bit (4) for methods, accessors and anonymous functions and
  arrows under a computed key. It uses kind 3 (an enumerable data property,
  as CreateDataPropertyOrThrow) for data members. A new kind bit 8 makes a
  getter or setter half enumerable, as object literal accessors are. Class
  elements are unchanged.
  - An anonymous class under a computed key is named the same way only
    when it has no static elements. The spec names a class before its
    static elements run, so a static `name` member must win and a static
    initializer can read the name. A class with static elements keeps
    `""`, as before. Fixing that means passing the run-time name into
    class creation. Note that V8 itself differs from the spec for a
    static `name` method under a computed key.
  - Files: `crates/ferrojs-compiler/src/codegen.rs` (object literal),
    `codegen/class.rs` (kind constants now `pub(super)`, `KIND_ENUMERABLE`),
    `crates/ferrojs-vm/src/interp/class.rs` (bit 8),
    `crates/ferrojs-bytecode/src/{ops,ctx}.rs` (op docs only).

## What it builds on

`origin/main` at 0631f4e (the merged Phase 1 work, D-135). It uses the
existing `DefineMethod` op and `set_function_name` from task 1.12e. No new
op, so no dispatch or opcode-numbering change. `ferrojs-core` is unchanged.

## Gate (all passed on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`: clean
- `cargo test --release`: all 64 test binaries pass
- Test262: **36333 passing**, 0 newly passing, 0 regressions
- Differential: node self-check 70/70 match. FerroJS: 60 match, 0 differ,
  5 pending, 5 skipped. `computed-names.js` fails on main without the fix.
- `tools/fuzz.sh smoke`: 16 targets, no crashes
- `tools/bench.sh check --write`: 54 benchmarks, none slower than 3%. The
  baseline was rewritten with the new counts (all within ±0.1%).
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped (no nightly), which passes because
  `ferrojs-core` is unchanged
- `tools/deny.sh`: advisories, bans, licenses, sources ok

No independent review: the change touches no `ferrojs-core`, `unsafe`, GC,
JIT or `(risky)` code (AUTOPILOT step 10). No decision entry: every number
from D-125 to D-139 is already used on a hold/ branch, and nothing here is
a hard-to-change choice. Kind bit 8 is documented on the op.
