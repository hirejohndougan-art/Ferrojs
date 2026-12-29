Status: HELD

# Side task: `elements_attrs` fuzz target

Branch `hold/side-elements-fuzz`, from `main` at 0631f4e (2026-12-24).
Files: `fuzz/fuzz_targets/elements_attrs.rs` (new), `fuzz/Cargo.toml`
(one `[[bin]]` entry), `fuzz/README.md` (one table row). No engine code
changed.

## What was built

A libFuzzer target that drives `ferrojs-vm`'s element store
(`crates/ferrojs-vm/src/elements.rs`) through random operations on up to
six arrays, ordinary objects and String objects with prototype chains, on
a verified heap (GC stress on one input in eight), and checks each result
against a Rust model written from the spec text:

- `define_property` with partial data and generic descriptors
  (ValidateAndApplyPropertyDescriptor, the Array exotic
  \[\[DefineOwnProperty\]\] length check);
- `set` through prototype chains holding non-writable elements, both
  sparse and String objects' frozen dense stores (OrdinarySet);
- `delete` of non-configurable elements;
- `set_integrity` (seal and freeze, after PreventExtensions, with a frozen
  array's `length` made read-only), `set_length_readonly`, `grow_length`;
- `set_length` stopping above a non-configurable element (ArraySetLength
  step 17);
- `init_string_elements` stores, with one-unit strings that are SameValue
  to them only by content;
- the readers the array built-ins use: `next_index`, `prev_index`,
  `entries`, `get_own_property`, `keys`.

Indices hit small values, a dense store's growth edge, the dense limit
(2^20) and the top of the index range, so stores grow, turn sparse and
shrink. Strings rooted only through the store catch missed tracer edges.
After every collection and at the end, every object's elements,
attributes, length, `length` writability and extensibility must match.

`object_model` already covers plain element get/set/delete/length; this
target covers the attribute, integrity and scan paths it leaves out.

## Builds on

Tasks 1.13a (element attributes, D-071), 1.13d (String object stores,
D-074), 1.13g (`next_index`/`prev_index`), 1.12d (arguments unmapping
hooks in `define_property`/`set_integrity`), all on `main`.

## Checks

- Two planted bugs were each caught within seconds and then reverted: a seal
  that left elements configurable, and a `set` that ignored an inherited
  non-writable element.
- 20-minute run: 761,086 inputs, no failures. No engine bug found.
- Full gate on the branch: PASS (fmt, clippy, tests, Test262, diff against
  node and ferrojs, fuzz smoke including the new target, bench (54, none
  slower), dispatch-flat, Miri skipped because ferrojs-core is unchanged
  and nightly can't be installed here, cargo-deny).
- Test262: 36,333 passing (no change against the baseline).
- No independent review: AUTOPILOT step 10 doesn't apply (no
  ferrojs-core, `unsafe`, GC or JIT change). No decision entry needed.
