# Fuzz targets

libFuzzer targets for FerroJS (decision D-014). They build on stable Rust
through `tools/fuzz.sh`; no nightly or `cargo-fuzz` install is needed.

| Target | What it checks |
| --- | --- |
| `value_bits` | Any 64 bits through `Value::from_bits_checked`: accepted bits decode and re-encode to the same bits |
| `bytecode_verify` | Any bytes through the bytecode verifier: no panics; accepted code disassembles, re-encodes to the same instructions, and runs on the toy context without panicking |
| `bytecode_asm` | Random instructions, long runs and labels through the assembler: unbound labels are reported, the code decodes to what was emitted, every jump lands on its label, the label table agrees, and each instruction is at its narrowest width |
| `value_roundtrip` | Every constructor's output is accepted by the checked decoder and decodes to what went in; `Value::number` keeps value, sign of zero and the right int32/double form |
| `gc_stress` | Generated allocation-heavy scripts (objects, ropes, closures, getters, thrown values) print the same and end the same way with and without GC stress on a small heap; the generator must only make scripts FerroJS runs |

| `gen_script` | Valid scripts generated from the input (bindings, operators, objects, functions, closures, `new`, loops, `try`/`throw`) run on a large heap, a small heap and under GC stress with the heap verifier: printed output and outcome must match, and compiler output must verify |

| `control_unwind` | Generated control flow (nested `try`/`catch`/`finally`, labelled blocks and loops, `break`/`continue` with and without labels, `switch` fall-through, `for`/`while`/`do`-`while` loops, `return` and `throw`, also from a called function) against a Rust model of the spec's completion records: the printed trace must match exactly |

| `gc_heap` | Random allocations (every size class and multi-chunk large cells), reference stores, root changes and collections on a `ferrojs-core` heap against a model: allocations are aligned, zeroed, non-overlapping and get the predicted slot size; after each collection exactly the reachable cells are live and unchanged, and the byte counts match |

| `test262_metadata` | Test262 front matter through the runner's metadata parser: any text never panics and only the block decides the answer; a random `Metadata` written in many YAML spellings parses back to itself, and planted mistakes are rejected |

| `object_model` | Random named-property operations (get, set, define with partial data and accessor descriptors, delete, prevent extensions) and element operations (get, set, delete, array length) on `ferrojs-vm` objects with prototype chains, checked against a Rust model of the spec algorithms; keys reach dictionary mode, indices reach sparse stores, and fresh strings held only by the heap catch missed tracer edges |

| `string_ropes` | Random allocations, atoms, concatenations, appends, prepends, flattenings and reads of VM strings (task 1.17 ropes) agree with plain UTF-16 vectors and `concat`'s shape rules, optionally under GC stress with the heap verifier on |

| `number_ops` | `%`, `**`, ToInt32/ToUint32, the bitwise, shift, relational and unary operators against exact references written in the target; the int32 fast paths give the same `Value` as the double paths and decline only results that aren't int32 |

| `engine_api` | Sequences of embedding-API operations (host functions that return, throw, echo or log their arguments; scripts that store results in globals; global `var`/`let`/`const` redeclaration and the TDZ; interrupt; stack overflow; a too-long string; a full heap), sometimes with GC stress: after each step every global matches a model of what ECMA-262 says it holds |

| `number_convert` | StringToNumber, Number::toString and the array-index parsers in `ferrojs_bytecode::number` against separately written references: the spec's grammar and whitespace list, exact non-decimal values, Rust's shortest digits, and number/string agreement on array indices |

| `array_sort` | `Array.prototype.sort` through the engine on arrays and array-likes with holes, `undefined`, values inherited from the prototype and objects with `toString`, against a model: stable order by ToString code units or by the comparator's ToNumber result (strings, `valueOf`, ±Infinity, `-0`), `undefined` last and never passed to the comparator, the tail deleted so prototype values show through; a throwing or non-callable comparator leaves the receiver unchanged; an inconsistent one still gives a permutation; a comparator's writes below `len` are overwritten or deleted, those above stay. Sometimes under GC stress |
| `math_builtins` | The 36 `Math` functions called from scripts (directly, through `call`, `apply`, a spread, or as a plain function value) with edge-value, string, symbol and side-effecting object arguments, against a model of §21.3.2: which arguments are converted and in what order, thrown values, exact results bit for bit, and the spec's special values exactly with other approximated results within a few ulps of Rust's `f64` methods |
| `number_format` | `toFixed`, `toExponential`, `toPrecision` and `toString(radix)` called from scripts (on primitives, Number objects, through `call`, and on a non-number `this`) against a model computed with exact big-integer arithmetic: the exact result string, or the right error in the spec's order; radix strings by property (digits, exact integers below 2^53, close to `x`) |
| `json_stringify` | `JSON.stringify` on generated values (edge numbers, strings full of escapes and lone surrogates, wrappers, arrays with holes, objects mixing index and named keys with hidden, inherited, getter, throwing and symbol-keyed properties, `toJSON`, cycles) with every kind of replacer and space, against a model of the spec algorithm: the text, `undefined` or the error, and the keys a replacer function saw, in order |
| `elements_attrs` | Element stores with attributes against a Rust model of the spec: defines with partial data descriptors, delete, sets through prototype chains that hold non-writable elements, sealing and freezing, a read-only or grown array `length`, ArraySetLength stopping at a non-configurable element, String objects' frozen dense stores, and the `next_index` / `prev_index` / `entries` readers; stores grow, turn sparse and shrink, and strings held only by the heap catch missed tracer edges |
| `array_callbacks` | `Array.prototype`'s callback methods (`every`, `filter`, the `find` family, `forEach`, `map`, `reduce`, `reduceRight`, `some`) on sparse arrays and array-likes with prototype elements, edge-of-range indices and ToLength-interesting lengths, with callbacks that add, delete and inherit elements, change `length` or throw: every call's arguments and the result must match a model that steps one index at a time, so the engine's hole-skipping shortcut can't skip or repeat an index |

## Running

```
tools/fuzz.sh smoke            # every target, 10 s each (the gate)
tools/fuzz.sh run value_bits   # one target until Ctrl-C, keeps fuzz/corpus/value_bits/
tools/fuzz.sh run value_bits 3600
```

For AddressSanitizer (useful once `ferrojs-core` has `unsafe` code):

```
cd fuzz && cargo +nightly fuzz run value_bits
```

A crash leaves its input in `fuzz/artifacts/<target>/`. Reproduce it with
`fuzz/target/<host>/release/<target> <file>`, fix the bug, and add a unit
test with that input to the crate that had the bug.

## Adding a target

Add `fuzz_targets/<name>.rs` and a `[[bin]]` entry in `Cargo.toml`. Assert
properties (round trips, agreement with a reference), not just "no panic".
