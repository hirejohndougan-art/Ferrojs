Status: HELD

# side-json-stringify-fuzz: a `JSON.stringify` fuzz target with a spec model

Branch `hold/side-json-stringify-fuzz`, based on `main` at 0631f4e
(the merged Phase 1 work, D-135).

## What was built

- `fuzz/fuzz_targets/json_stringify.rs` (new target `json_stringify`,
  listed in `fuzz/Cargo.toml` and `fuzz/README.md`). It builds a value
  tree from the input and one `JSON.stringify` call, and checks the
  engine against a Rust model of §25.5.2 written from the spec text:
  - values: edge numbers (signed zeros, NaN, the infinities, exponent
    forms, the largest and smallest doubles), strings full of control
    characters, quotes, backslashes, U+2028 and lone or paired
    surrogates, symbols, functions, `Number`/`String`/`Boolean`
    objects, arrays with holes and a named extra property, plain
    objects mixing index keys, not-quite indices (`"01"`, `"-0"`,
    `"4294967295"`) and names, with non-enumerable, inherited, getter,
    throwing-getter and symbol-keyed properties, `toJSON` methods
    (returning a value, or their key argument), and cycles;
  - replacers: missing, junk, a function (logs keys; may drop `"b"` or
    turn strings into their length), or an array of strings, numbers,
    wrappers and junk; spaces: missing, junk, numbers (clamped to 10),
    strings (cut to 10 units) and wrappers;
  - checked: the result text, `undefined`, the cycle `TypeError` or the
    thrown value, and the exact key sequence a replacer function saw.
- Engine reused between inputs (like `math_builtins`), about 1,000
  executions a second.
- Mutation check: breaking the model's key ordering, `toJSON` key
  argument, gap truncation or property-list deduplication is caught
  within seconds.

## Findings

- No engine bug found in 300 s plus the gate's smoke run.
- Two known gaps had to be steered around (not new bugs):
  - string literals can't hold lone surrogates yet (D-044), so such
    strings are built with `String.fromCharCode`;
  - accessors under array-index keys don't exist yet (D-071):
    `Object.defineProperty(o, "0", { get })` fails uncatchably, so the
    generator puts getters only under non-index keys. When accessor
    elements land, drop the `index` check in `Gen::val` so the target
    covers them.

## Gate

All steps passed on this branch: fmt, clippy, `cargo test --release`,
Test262 (36,333 passing, 0 new, 0 regressions), differential test
(node: 64/64 match; ferrojs: 55 match, 4 pending, 5 skipped), fuzz smoke
(every target, `json_stringify` included), benchmarks (54, none slower
than 3%; baseline counts rewritten by `--write`), dispatch, Miri (skipped:
`ferrojs-core` unchanged), cargo-deny.

No independent review: the change is a fuzz target only (no
`ferrojs-core`, `unsafe`, GC or JIT code). No decision entry.
