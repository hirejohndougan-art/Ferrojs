Status: HELD

# side-string-corpus — differential corpus for string methods

Branch `hold/side-string-corpus`, built on `origin/main` at 0631f4e (the
merged Phase 1 work, D-135). Tests only: no engine code changed.

## What was built

Six new files in `tests/diff/strings/`, which go much deeper than the one
32-line `builtins/string-methods.js` on main:

- `receivers.js`: every `String.prototype` method on non-string, `null`
  and `undefined` receivers; the order in which `this` and the arguments
  are converted (logged through `toString`/`valueOf`); a throwing
  conversion stopping the later ones; symbols as receiver and argument;
  `toString`/`valueOf` brand checks.
- `positions.js`: a table of 27 position values (NaN, -0, fractions,
  ±Infinity, ±1e300, numeric strings, booleans, arrays, objects) through
  21 methods; missing vs undefined arguments; `lastIndexOf` with NaN;
  RangeErrors of `repeat` and `padStart`; ToUint32 wrapping of the
  `split` limit; ToUint16 in `fromCharCode`; `fromCodePoint` errors.
- `surrogates.js`: code-unit indexing that splits pairs, `codePointAt`,
  `split('')`, padding that cuts a pair, supplementary case mapping
  (Deseret), `isWellFormed`/`toWellFormed` on nine lone-surrogate cases,
  code-unit sort order, spread pairing, surrogate property keys.
- `split-pad-trim.js`: separator conversion (`undefined`, `null`,
  numbers, booleans), limit-before-separator order, `@@split` hooks on
  objects (undefined/null/non-callable), filler truncation and when the
  filler is converted, the 25 code points `trim` removes and 9 it must
  keep, the same set in `Number`/`parseInt`/`parseFloat`.
- `string-objects.js`: String exotic objects (index and `length`
  descriptors, read-only indices in sloppy and strict code,
  `defineProperty` over indices, own-key order), primitive strings,
  `String()` vs `new String()` with symbols, subclassing `String`,
  wrapper equality.
- `pending-raw-iterator.js` (listed in `pending.txt`): `String.raw` and
  `String.prototype[@@iterator]`, which are still on the unfinished
  lists. Kept apart so the rest runs.

Left out on purpose: whether a primitive separator's `@@split` is looked
up. FerroJS follows the current draft (objects only); Node 22 follows
ES2025. Test262 decides that one.

## Found on the way (not fixed here; not bugs in this branch)

- `Object.getOwnPropertyNames(String.prototype)` and
  `Object.getOwnPropertySymbols(Array.prototype)` throw `undefined`
  (the unfinished-list guard, 1.13a). It is deliberate, but an uncaught
  `undefined` is a poor message; a later task could throw a TypeError
  naming the missing feature.
- Lone surrogates in string literals are refused by the compiler ("not
  supported by FerroJS yet"); the corpus builds them with
  `String.fromCharCode`.
- `Reflect`, tagged templates, `for-in` over a String object and
  `Array.from` are not on main yet, so the corpus avoids them.

## Gate (2026-12-27, on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -D warnings`: pass
- `cargo test --release`: 448 passed, 0 failed
- Test262: 36333 passing (baseline 36333, 0 new, 0 regressions)
- jsdiff `--engine node`: 70/70 match; `--engine ferrojs`: 60 match,
  0 differ, 5 pending (4 earlier + `strings/pending-raw-iterator.js`)
- `tools/fuzz.sh smoke`: pass
- `tools/bench.sh check --write`: 54 benchmarks, none slower; the
  rewritten baseline differed only by noise and was not committed
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no CI Miri needed)
- `tools/deny.sh`: pass

No independent review: AUTOPILOT step 10 does not apply (tests only).
No decision entry: none needed (and D-125 to D-139 are all taken on
hold/ branches).
