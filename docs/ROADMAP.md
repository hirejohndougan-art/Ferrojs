# FerroJS roadmap and task queue

The autopilot works through this file top to bottom (see `docs/AUTOPILOT.md`).
Phases come from `docs/PLAN.md`. Only the current phase is broken into
run-sized tasks; the monthly review breaks down the next one.

Status marks: `[ ]` to do · `[~]` in progress · `[x]` done · `[!]` stuck.
`(risky)` means an independent review is required before merging.
`(needs John)` means a design change waits on John (D-062); runs skip it.
`needs: X.Y` lists tasks that must be done first.
Which model does the work: `docs/AUTOPILOT.md` step 10a (D-058).

## Timeline targets (from the plan; rough)

| Phase | Target | Gate to pass before the next phase |
| --- | --- | --- |
| 0. Quality system | Dec 2026 | Differential harness, fuzzing and benchmarks run in the gate |
| 1. Core engine | Jan–Feb 2027 | Runs real scripts; interpreter within 2× QuickJS |
| 2. Full language and built-ins | Mar–Aug 2027 (likely later, D-056) | 100% of Test262 for the current edition (D-056) |
| 3. Baseline JIT and inline caches | Sep–Oct 2027 | Faster than QuickJS and Boa on the suite |
| 4. Warm starts, embedding API 1.0 | Nov 2027 | Repeat-run startup ahead of V8 with code cache |
| 5. Optimizing tier, moving GC | 2028 | Steady climb toward V8 parity |
| 6. WebAssembly | Alongside 5 | Wasm spec tests and JS API tests |
| 1.0 release | ~9–12 months in | 100% Test262 for the current edition, adoption items 1–5, 7, 8 |

## How overall completion is measured

The daily update reports one percentage for the whole project (to 1.0 plus
V8-competitive speed). Each phase has a fixed weight, roughly its share of
the total work; a phase counts as done in proportion to its progress.

| Phase | Weight | Progress within the phase |
| --- | --- | --- |
| Planning and setup (done before autopilot) | 2% | done |
| 0. Quality system | 3% | finished tasks ÷ tasks |
| 1. Core engine | 12% | finished tasks ÷ tasks |
| 2. Full language and built-ins | 35% | Test262 pass rate (D-056) (until then, finished tasks ÷ tasks if that is higher) |
| 3. Baseline JIT and inline caches | 10% | finished tasks ÷ tasks |
| 4. Warm starts, embedding API 1.0 | 5% | finished tasks ÷ tasks |
| 5. Optimizing tier, moving GC | 23% | finished tasks ÷ tasks |
| 6. WebAssembly | 7% | finished tasks ÷ tasks |
| 1.0 release | 3% | finished release tasks ÷ tasks (none listed yet; Test262 now finishes in Phase 2, D-056) |

A phase with no task list yet counts as 0%. When the monthly review breaks a
phase into tasks, the weights stay the same. Change weights only in a
monthly review, with the reason logged, so the number stays comparable from
day to day.

## Done before the autopilot started

- [x] Value representation, NaN-boxing (`ferrojs-value`, D-001)
- [x] CI: fmt, clippy, tests on Linux, macOS, Windows
- [x] Test262 runner, pinned suite, baseline gate (D-011)

## Phase 0 — Finish the quality system

- [x] 0.1 (2026-11-19) Differential harness: run a JS file on FerroJS and Node.js (via the
  existing Node driver) and compare printed output and thrown errors. Add a
  `tests/diff/` corpus and a gate step. Until FerroJS runs JS, the harness
  is tested with Node vs Node.
- [x] 0.2 (2026-11-19) Fuzzing scaffold: `cargo-fuzz` targets for `ferrojs-value`
  (`from_bits_checked`, round trips). Short smoke run in the gate; document
  how to run long sessions. Later targets get added as components land.
- [x] 0.3 (2026-11-19) Benchmark harness: `iai-callgrind` (now `gungraun`, D-015) instruction-count benchmarks
  in a `ferrojs-bench` crate, with a stored baseline and a 3% regression
  check in the gate. Start with value encoding micro-benchmarks.
- [x] 0.4 (2026-11-19) Miri job on `ferrojs-core` (empty for now, but wired into the gate
  and CI so every later `unsafe` addition is checked).
- [x] 0.5 (2026-11-20) Progress dashboard: a script that writes Test262 pass counts per
  directory and benchmark numbers to `docs/reports/dashboard.md`.

## Phase 1 — Core engine

Order matters: each task builds on the ones above it.

- [x] 1.1 (2026-11-20) Architecture spec: write `docs/ARCHITECTURE.md` covering frames,
  bytecode format, op-definition language, heap layout, GC interface,
  shapes and inline caches, in enough detail for later runs. Log the
  remaining planned decisions (GC, frames, tail calls, parser) in
  `DECISIONS.md`.
- [x] 1.2 (2026-11-20) (risky) Heap cage in `ferrojs-core`: reserve the 4 GB region,
  32-bit offsets, bump allocation, guard pages (D-002). needs: 1.1
- [x] 1.3a (2026-11-20) (risky) Collector core in
  `ferrojs-core`: size-class chunks with free lists (D-022), side mark
  bitmaps, explicit mark stack, sweep with poisoning, chunk reuse, a
  `Trace` callback for cell layouts, heap verifier, and a randomized
  collect-on-every-allocation stress test. Roots are passed in by the
  caller. needs: 1.2
- [x] 1.3b (2026-11-21) (risky) Lifetime-branded handles on top of 1.3a (D-023): `Cx`,
  `NoGc`, `Gc<'a, T>`, `Unbound<T>`, scoped `Root`s on a handle stack,
  `Global` table, the write-barrier API, and GC stress mode (collect on
  every allocation) wired into `Cx`; no code may assume objects stay put.
  Compile-fail tests for the rooting rules. needs: 1.3a
- [x] 1.4 (2026-11-21) Op-definition language: a Rust macro that defines each bytecode
  op once and generates the interpreter handler (later also the
  copy-and-patch stencil and optimizer lowering). needs: 1.1
- [x] 1.5 (2026-11-21) Parser integration: oxc AST in, plus an early-error pass. Run
  Test262's syntax (negative parse) tests through it. Pin oxc per D-018
  (newest release whose `rust-version` the toolchain meets). needs: 1.1
- [x] 1.6a (2026-11-21) Bytecode compiler, part 1a: function bodies with
  parameters and uncaptured locals in registers; number, boolean, null
  and `undefined` literals; unary, binary, logical, conditional,
  assignment, compound assignment and update expressions; `if`, loops,
  labels, `break`/`continue`, `return`, `throw`. Adds the arithmetic,
  comparison, equality and bitwise ops it needs. Anything else is a
  clean "unsupported" error. needs: 1.4, 1.5
- [x] 1.6b (2026-11-21) Bytecode compiler, part 1b: the TDZ marker value
  and run-time TDZ checks where the compiler can't prove them away,
  assignment to `const` (TypeError), `switch`. needs: 1.6a
- [x] 1.6c (2026-11-21) Bytecode compiler, part 1c: `try`/`catch`/`finally` with the
  exception table (ARCHITECTURE.md §3.6), including `break`, `continue`
  and `return` through `finally`. needs: 1.6b
- [x] 1.6d (2026-11-21) Bytecode compiler, part 1d: nested functions,
  closures and calls (`CreateClosure`, `Call`/`TailCall` returning to
  the dispatch loop per ARCHITECTURE.md §3.3–3.4), captured variables in
  environments, per-iteration `let` bindings; the toy context grows
  frames, closures and environments to run them. needs: 1.6c
- [x] 1.6e (2026-11-23) Bytecode compiler, part 1e: scripts
  and globals: `compile_script`, global var/function/let/const
  declarations, `LoadName`/`StoreName` for top-level and undeclared
  names (ReferenceError, sloppy implicit globals), global TDZ and const,
  `this` in strict functions; the toy context grows globals and interned
  name strings. needs: 1.6d
- [x] 1.6f Bytecode compiler, part 1f: string values: string literals and
  templates in the constant pool, `typeof`, `+` concatenation and
  Number::toString in the toy. needs: 1.6e
- [x] 1.6g (2026-11-23) Accept sloppy-mode call expressions as assignment targets
  (runtime `ReferenceError`; the 7 Annex B failures, D-032). needs: 1.6e
- [x] 1.7a (2026-11-25, risky; reviewed; CI Miri passed in run 45558416159
  once the repo went public) Core handle API for the interpreter: a checked way to
  turn a raw cell offset held in a register `Value` into a `Gc` handle
  (`NoGc::handle(offset) -> Option<Gc>`, live-cell check under the
  verifier), with tests. Every VM task needs it: registers hold raw
  values (ARCHITECTURE.md §2) and cells are only readable and writable
  through `Gc` handles. Core change: CI Miri required. needs: 1.3b
- 1.7 Interpreter (split 2026-11-23, D-047; merged 2026-11-25 with 1.7a):
  - [x] 1.7b (2026-11-23; merged 2026-11-25) Interpreter core: frame stack (ARCHITECTURE.md §3)
    rooted through an anchor cell, function and environment cells, calls,
    proper tail calls, returns, exception unwinding, interrupts, stack
    overflow; every compiled function case matches the toy context, also
    under GC stress. needs: 1.3b, 1.6d, 1.7a
  - [x] 1.7c (2026-11-24; merged 2026-11-25, D-050) Strings and globals in the interpreter: string values beyond
    atoms (concatenation, Number::toString, comparisons), the global
    object and global lexical environment; the script cases (1.6e, 1.6f)
    match Node.js. needs: 1.7b, 1.8b
  - [x] 1.7d (2026-11-25, D-052) Dispatch cost against the op count (D-036): a benchmark that
    shows it stays flat as ops are added. needs: 1.7b
  - [x] 1.7e (2026-11-25, D-053) Property access (added 2026-11-25: nothing on the roadmap
    compiled `o.x` yet, and 1.8d, 1.9, 1.12b–e and 1.13 all need it):
    property ops in the bytecode, object literals with data properties
    and computed keys, `o.x` / `o[k]` reads, writes, compound and update
    assignment, `delete`, `in`, method calls with `this`; in the
    compiler, the toy context and the interpreter (on 1.8's objects).
    Getters, setters, spread and `__proto__` in literals stay
    unsupported until 1.8d and 1.13. needs: 1.7c, 1.8c
- [x] 1.8a (2026-11-23) Objects and shapes, part a: new
  `ferrojs-vm` crate with the cell tracer, string cells and atoms,
  shape transition trees with the prototype, ordinary objects with
  inline and out-of-line slots, data-property get/set/define, model-
  checked under GC stress. needs: 1.3b
- [x] 1.8b (2026-11-23) Objects, part b: delete,
  attribute changes (ValidateAndApplyPropertyDescriptor for data
  properties), dictionary mode (ARCHITECTURE.md §7.2), non-extensible
  objects. needs: 1.8a
- 1.8d Objects, part d (split 2026-11-25: accessors in the object model,
  calling them, and the key table are three run-sized changes):
  - [x] 1.8d (2026-11-25, D-055) Accessor properties in the object model:
    accessor pair cells, `get`/`set` handing back the getter or setter,
    `define_property` with partial descriptors
    (ValidateAndApplyPropertyDescriptor). needs: 1.8b
  - [x] 1.8e (2026-11-25, D-059) Call getters and setters from the
    interpreter's property ops (a frame for the call, D-036), and compile
    `get` / `set` in object literals. Global-name accessors wait for
    1.13's `Object.defineProperty` (none can be made before). needs: 1.8d, 1.7
  - [x] 1.8f (2026-11-25, D-060) The key table for large shapes (hashed lookup for
    shared and dictionary shapes, D-038/D-039 simplifications).
    needs: 1.8b
- [x] 1.8c (2026-11-23) Objects, part c: indexed properties in the elements store
  (packed, holey, sparse) and Array length. needs: 1.8a
- [x] (2026-11-25, D-054; merged 2026-11-25) 1.9 Minimal embedding API and a `ferrojs` command-line binary that
  runs a script and prints uncaught errors. needs: 1.7
- 1.10 Run Test262 on the real engine (split 2026-11-25: Test262's own
  harness, `assert.js` and `sta.js`, needs functions that carry
  properties, `new`, `instanceof` and error objects, none of which
  existed; the old entry only listed 1.9):
  - [x] 1.10a (2026-11-25, risky, D-057) Functions as
    ordinary objects: closure and host function cells get the object
    header (shape, elements, slots), so `f.x = 1` works; the
    `Object.prototype` and `Function.prototype` intrinsics; `prototype`,
    `name` and `length` on functions. Core: object layout. needs: 1.7,
    1.8d, 1.9
  - [x] 1.10b (2026-11-25, risky, D-061) `new` and `instanceof` for ordinary functions:
    \[\[Construct\]\] (OrdinaryCreateFromConstructor, `this` in the new
    frame, returning an object), `new.target`, OrdinaryHasInstance.
    needs: 1.10a
  - [x] 1.10c (2026-12-22, D-064) Error objects: the engine throws real `Error`,
    `TypeError`, `ReferenceError`, `SyntaxError` and `RangeError`
    objects (constructor, `name`, `message`, prototype chain), and the
    constructors exist as globals; a minimal `String()` for values the
    harness prints. The rest of 1.13 stays there. needs: 1.10b
  - [x] 1.10d (2026-12-22, D-065) Hook the Test262 runner's `ferrojs` engine to the real
    engine; `print`, `$262` host object. First real baseline. Also
    regenerate `docs/reports/dashboard.md` (`tools/dashboard.sh`; it
    still shows the 2026-11-20 state). needs: 1.10c
- [x] 1.16 (2026-12-22, D-066) Scaling benchmarks (D-062, added 2026-12-22): benchmarks that
  run the same workload at size N and 2N (string built with `+=` in a
  loop, array grown by index, object with many properties added, a
  collection with a large live set) and a check, in `tools/bench.sh`,
  that the 2N count stays under about 2.2× the N count (linear), so a
  quadratic path fails the gate. needs: 1.10b
- [x] 1.17 (2026-12-22, D-067) Linear string building (D-066, added 2026-12-22): `s += 'x'` in a
  loop copies the whole string each time (scaling ratio 3.06×). Ropes or
  an append buffer for concatenation results, flattened on demand;
  remove `scaling/scaling/run.concat` from `conformance/scaling-known.txt`.
  needs: 1.16
- [x] 1.11 (2026-11-23) Host hooks for randomness, clocks and job ordering (D-008).
- 1.12 Bytecode compiler, part 2 (split 2026-11-23: everything but
  default values needs objects, iterators or the interpreter):
  - [x] 1.12a (2026-11-23) Default parameter values: left-to-right
    initialization, parameter TDZ, `length` (D-046). needs: 1.6d
  - [x] 1.12b (2026-12-24, merged) Rest parameters, spread arguments and array literals.
    needs: 1.7, 1.8c
  - [x] 1.12c (2026-12-24, merged) Destructuring (declarations, parameters, assignment,
    catch), with the iterator protocol for arrays. needs: 1.12b, 1.8b,
    1.13c (`Symbol.iterator`, D-063)
  - [x] 1.12d (2026-12-24, merged) The arguments object (mapped and unmapped), sloppy `this`.
    needs: 1.7, 1.8c
  - [x] 1.12e (2026-12-24, merged) Classes: constructors, methods, fields, `super`.
    needs: 1.7, 1.8e
  - [x] 1.12f (2026-12-24, merged) Generators as state machines. needs: 1.7, 1.12c
  - [x] 1.12g (2026-12-24, merged) Async functions and await. needs: 1.12f, 1.14
- 1.13 Basic built-ins (split 2026-12-22, D-063; hand-written, one file
  each under `crates/ferrojs-vm/src/builtins/`, with `// Step N.`
  comments; spec generation comes in Phase 2; Error types are 1.10c):
  - [x] 1.13a (2026-12-24, merged) `Object`: the constructor, `defineProperty(ies)`,
    `getOwnPropertyDescriptor(s)`, `getOwnPropertyNames`, `keys`,
    `values`, `entries`, `getPrototypeOf`, `setPrototypeOf`, `create`,
    `assign`, `freeze`/`seal`/`preventExtensions` and their `is…`
    tests; `Object.prototype` `hasOwnProperty`, `isPrototypeOf`,
    `propertyIsEnumerable`, `toString`, `valueOf`. needs: 1.10c
  - [x] 1.13b (2026-12-24, merged) `Function.prototype` `call`, `apply`, `bind` (bound
    function objects, `[[Construct]]` through them) and a minimal
    `toString`. needs: 1.10c
  - [x] 1.13c (2026-12-24, merged) Symbols: symbol cells, `Symbol()`, `description`,
    `Symbol.for`/`keyFor`, the well-known symbols, symbol-keyed
    properties, `typeof`. needs: 1.13a
  - [x] 1.13d (2026-12-24, merged) Primitive wrappers and conversions: ToPrimitive (with
    `valueOf`/`toString` and `Symbol.toPrimitive`), ToObject, `Boolean`
    and `Number` (constructors, statics, `toString(radix)`, `toFixed`,
    `toPrecision`, `toExponential`); bind sloppy `this` once per call
    (D-059 gap). needs: 1.13a, 1.13c
  - [x] 1.13e (2026-12-24, merged) `String`: the constructor, `fromCharCode`/`fromCodePoint`,
    and the `String.prototype` methods that need no RegExp (`charAt`,
    `charCodeAt`, `codePointAt`, `indexOf`, `slice`, `substring`,
    `split` by string, `trim…`, case mapping, `padStart`/`padEnd`,
    `repeat`, `includes`, `startsWith`, `endsWith`, `at`, `concat`).
    needs: 1.13d
  - [x] 1.13f (2026-12-24, merged) `Array`, part 1: the constructor, `isArray`, `of`, and
    `push`, `pop`, `shift`, `unshift`, `slice`, `splice`, `concat`,
    `join`, `toString`, `indexOf`, `lastIndexOf`, `includes`,
    `reverse`, `fill`, `at`. needs: 1.13a, 1.12b
  - [x] 1.13g (2026-12-24, merged) `Array`, part 2: callback methods (`forEach`, `map`,
    `filter`, `reduce`, `reduceRight`, `some`, `every`, `find…`,
    `findLast…`) and a stable `sort`. needs: 1.13f, 1.13b
  - [x] 1.13h (2026-12-24, merged) `Math` (random through the host hook, D-041). needs: 1.10c
  - [x] 1.13i (2026-12-24, merged) `JSON.parse` and `JSON.stringify`, with a fuzz target for
    `parse`. needs: 1.13e, 1.13f
- [x] 1.14 (2026-12-24, merged) Promise and the job queue.
- [x] 1.15 (2026-12-24, merged) Benchmarks against QuickJS (or the closest available engine);
  record the interpreter-vs-QuickJS ratio. Phase 1 gate: real scripts run
  and the interpreter is within 2× of QuickJS.

## Phase 2 — Full language and built-ins

Gate: 100% of Test262 for the current ECMAScript edition, before any JIT
work starts (John, 2026-11-25, D-056). Broken into tasks 2026-12-30 from a
chat session with John, from a probe of 63 language features on `main` and
the missing Test262 runs per directory (36,473 of 103,348 pass). "Missing"
counts below are runs, taken that day; they overlap where a test needs
several features. Split a task that turns out larger than one run
(AUTOPILOT.md step 5). Every new built-in brings its differential corpus
file, takes finished files off `tests/diff/pending.txt`, and gets a fuzz
target when it parses or decodes input.

### 2A. Housekeeping first

- [ ] 2.1 Merge `hold/side-case-oracle` (HELD, its own gate and CI passed)
  onto `main` after a full gate, and rewrite `conformance/bench-baseline.txt`
  with the gate's toolchain (`tools/bench.sh check --write`): the speed fixes
  merged on 2026-12-30 (D-141) kept the older, higher counts.
- [ ] 2.2 Arrays past 2^20 elements: `DENSE_LIMIT` (D-040) turns a store
  sparse at 1,048,576, where every lookup is linear, so building a
  2,000,000-element list by `push` or `a[i] = i` doesn't finish in 40 s
  (1,000,000 takes 0.9 s; the old 16 MiB heap hid this). Keep stores that
  fill in order dense up to what the heap allows, and give sparse stores a
  lookup that isn't linear. Tests at 4,000,000 elements, and a scaling pair
  for the sparse store. This is the elements store, not the heap design; if
  a fix needs a `ferrojs-core` layout change, AUTOPILOT.md step 7 applies.
- [ ] 2.3 Error messages a person can use: `x is not defined` instead of `a
  name is not defined`, `o.f is not a function` instead of `not a function`,
  and calling a missing method (`[1].flat()`) must report its TypeError
  instead of `Uncaught undefined`. Then `Error.prototype.stack` (function,
  file, line).
- [ ] 2.4 Scope of "100%": list which of the 103,348 runs the Phase 2 goal
  covers. `docs/PLAN.md` excludes `staging`, Stage 3 proposals and Intl
  (reported separately), but the pass rate counts them. Use Test262's
  `features.txt` and the current edition. Show both rates on the dashboard;
  keep the headline rate as it is and put the question of changing it in
  `docs/QUESTIONS.md`.

### 2B. Everyday language

- [ ] 2.5 `for-in` statements (EnumerateObjectProperties order, prototype
  chain, deletion during the loop).
- [ ] 2.6 `for-of` statements with IteratorClose on `break`, `return`,
  `throw` and labels; per-iteration bindings; destructuring heads
  (`for-of` 94 of 751 files).
- [ ] 2.7 String iterators (`String.prototype[@@iterator]`): array patterns,
  spread and `yield*` over strings.
- [ ] 2.8 Arrows: `this`, `super`, `super()`, `new.target` and `arguments`
  inside arrows, class field initializers included; spread in `super(...)`.
- [ ] 2.9 Object literals: spread, `__proto__: v`, `super` in methods,
  anonymous-function names under computed keys and in assignments
  (`=`, `??=`, `||=`, `&&=`).
- [ ] 2.10 Optional chaining and optional calls, `delete a?.b` included.
- [ ] 2.11 Tagged templates: the frozen template object, one per site; and
  `String.raw`.
- [ ] 2.12a Private fields and `#x in o` (static ones included).
- [ ] 2.12b Private methods and accessors; the class directories'
  remaining failures (about 5,000 files in `class` still don't pass, most
  of them for private names). needs: 2.12a
- [ ] 2.13 Strings with lone surrogates in literals, templates and property
  names; `isWellFormed` and `toWellFormed` against them.
- [ ] 2.14a Accessor elements: getters and setters on index keys, in
  literals, classes and `defineProperty`; they end an argument's mapping.
- [ ] 2.14b The rest of `Object` (3,056 missing): `fromEntries`, `groupBy`,
  `__defineGetter__` and the like, `__proto__`. needs: 2.14a
- [ ] 2.15 `Symbol.hasInstance` (script-defined, and
  `Function.prototype[@@hasInstance]`), and the rest of `Symbol`,
  `Symbol.species` included.
- [ ] 2.16 The rest of `Array` (2,123 missing): `from`, `fromAsync` once
  2.20 exists, `flat`, `flatMap`, `copyWithin`, `toSorted`, `toReversed`,
  `toSpliced`, `with`, `@@unscopables`. needs: 2.6, 2.7

### 2C. Async, generators and iterators

- [ ] 2.17 `Promise` statics (1,038 missing): `all`, `allSettled`, `any`,
  `race`, `try`; `AggregateError`. needs: 2.6
- [ ] 2.18 (risky) Async generators: the request queue, `yield`, `yield*`,
  `return`, AsyncFromSyncIterator (about 800 files in the two
  `async-generator` directories). needs: 2.17
- [ ] 2.19 `for await` (92 of 1,234 files). needs: 2.6, 2.18
- [ ] 2.20 Remaining generator and async gaps, listed in D-100 and
  `docs/held/COMBINED.md`; `Array.fromAsync`. needs: 2.16, 2.19
- [ ] 2.21 `Iterator` and its helpers (1,342 missing). needs: 2.6

### 2D. Collections and binary data

- [ ] 2.22 `Map` and `Set` (insertion order, changes during iteration, the
  set-algebra methods) with linear-time tables and a scaling pair.
  needs: 2.6
- [ ] 2.23 (risky) `WeakMap`, `WeakSet`, `WeakRef`,
  `FinalizationRegistry`. They need weak cells in the collector; a change to
  the collector's design is Proposed (needs John), D-062. needs: 2.22
- [ ] 2.24 (risky) `ArrayBuffer` (resizable, `transfer`) and `DataView`
  (1,562 missing). Buffer memory outside the heap cage would be a heap
  design change: D-062.
- [ ] 2.25a (risky) Typed arrays, part 1: the exotic object, constructors,
  element access and out-of-bounds rules. needs: 2.24
- [ ] 2.25b Typed arrays, part 2: the prototype methods (4,336 missing for
  both parts). needs: 2.25a, 2.16
- [ ] 2.26 `Uint8Array` base64 and hex. needs: 2.25b
- [ ] 2.27 (risky) `SharedArrayBuffer`, `Atomics` and the multi-agent host
  hooks (982 missing). Restores two of D-096's five ids. needs: 2.25a

### 2E. Built-ins

- [ ] 2.28a `BigInt`, part 1: the value and its cell, literals, arithmetic
  and comparison. A new value kind touches D-001: use the pointer tag the
  encoding already allows, or propose it (needs John).
- [ ] 2.28b `BigInt`, part 2: the constructor, `asIntN`, `toString`,
  conversions, and the typed array kinds. needs: 2.28a, 2.25a
- [ ] 2.29a RegExp, part 1: `regress` behind the engine (literals, `exec`,
  `test`, flags, `lastIndex`, named groups, `d` and `v` flags), with a step
  or time limit so a bad pattern can be interrupted, and a fuzz target.
- [ ] 2.29b RegExp, part 2: `@@match`, `@@matchAll`, `@@replace`,
  `@@search`, `@@split` and the `String` methods that use them, `escape`,
  Annex B syntax (3,372 missing for both parts). needs: 2.29a, 2.7
- [ ] 2.30 The rest of `String` (893 missing): `normalize`,
  `localeCompare`, Annex B HTML methods. needs: 2.29b
- [ ] 2.31a `Reflect` (306 missing).
- [ ] 2.31b (risky) `Proxy`: all 13 traps with their invariants, through
  every internal method (607 missing). needs: 2.31a, 2.14a
- [ ] 2.32a `Date`, part 1: time values, UTC, parsing, getters and setters
  through the clock hook.
- [ ] 2.32b `Date`, part 2: local time and time zones, strings, Annex B
  (1,220 missing for both parts). needs: 2.32a
- [ ] 2.33 Global functions: `encodeURI`, `decodeURI` and their component
  forms, `escape`, `unescape` (346 missing in the four URI directories).
- [ ] 2.34 `Function`: the global constructor and the ones for generators
  and async functions, `toString` source text, `caller` and `arguments`
  rules (815 missing). needs: 2.36
- [ ] 2.35 The rest of `Math`, `JSON`, `Number`, `Boolean` and the error
  types (256, 146, 116, 29 and 242 missing).

### 2F. Scopes, eval and modules

- [ ] 2.36 Indirect `eval` and the compile-at-run-time path, with the
  host's permission hook.
- [ ] 2.37 (risky) Direct `eval`: dynamic scopes, `var` hoisting out of it.
  Restores the other three D-096 ids. needs: 2.36
- [ ] 2.38 `with` statements and `@@unscopables` (16 of 181 files).
  needs: 2.37
- [ ] 2.39 Annex B language: functions in blocks and in `if`, `var` over a
  catch parameter, HTML-like comments, call assignment targets in patterns
  (845 missing). needs: 2.37
- [ ] 2.40a Modules, part 1: records, linking, `import` and `export`, live
  bindings, namespace objects, cycles; the host loader hook.
- [ ] 2.40b Modules, part 2: top-level `await`, dynamic `import()`,
  `import.meta`, JSON modules and import attributes (`dynamic-import` 376 of
  1,005 files). needs: 2.40a, 2.17
- [ ] 2.41 Early errors and identifiers: the syntax tests that still fail
  (`identifiers` 120 missing, `literals` 151, Unicode version included).

### 2G. Features whose edition 2.4 settles

Do these once 2.4 says they belong to the current edition; otherwise they
come after the Phase 2 gate, behind a flag.

- [ ] 2.42 `using`, `await using`, `DisposableStack`,
  `AsyncDisposableStack`, `SuppressedError`. needs: 2.4, 2.19
- [ ] 2.43 `Temporal` through `temporal_rs` (9,232 missing). Split by type
  first. needs: 2.4, 2.28b
- [ ] 2.44 Newer `Math`, `JSON` and other methods the probe found missing
  (`Math.sumPrecise`, `Math.f16round`, `JSON.rawJSON`). needs: 2.4
- [ ] 2.45 `ShadowRealm`, decorators and auto-accessors. needs: 2.4

### 2H. Safety and speed

- [ ] 2.46 Long fuzz run: every target for at least 30 minutes, from a kept
  corpus; fix or file each finding. Repeat after 2.31b and 2.40b.
- [ ] 2.47 (risky) Security review of `ferrojs-core` and every `unsafe`
  block by a fresh reviewer, plus limits a host relies on (heap, stack,
  interrupts inside built-ins and RegExp). needs: 2.29a
- [ ] 2.48 The one-time crash from 1.12e (`docs/held/1.12e.md`): run Test262
  50 times with core dumps on, under GC stress as well; find it or record
  that it didn't come back.
- [ ] 2.49 Measure against QuickJS again (`tools/vs-quickjs.sh`; 8.0× slower
  before Phase 1 merged, D-116, and the Phase 1 goal is 2×). Record the
  ratio and file a task for each of the largest costs.
- [ ] 2.50 Memory per named property: an object with 130,000 of them filled
  16 MiB. Measure, and shrink it inside the current design; a layout change
  is John's (D-062).

### 2I. Real programs (John, 2026-11-20)

- [ ] 2.51 `realworld/` harness: pinned npm packages run on FerroJS and
  Node.js through the differential tool, with a pass count on the
  dashboard; a package that passes joins the gate and must keep passing.
  Start with lodash, marked and date-fns. needs: 2.29b, 2.40a
- [ ] 2.52 React and ReactDOM server rendering, Vue, jQuery on a minimal DOM
  stub. needs: 2.51
- [ ] 2.53 The TypeScript compiler, Babel, a bundler, a JSON-heavy workload;
  JetStream, Octane and SunSpider from GitHub. needs: 2.51
- [ ] 2.54 Weekly profile of the corpus against V8, QuickJS and Boa; slow
  spots become tasks here. needs: 2.51

Live websites need a browser (Ironswift) and open internet; that work is
planned after FerroJS can be embedded in Ironswift.

### 2J. Platform and finish

- [ ] 2.55 Built-in TypeScript: type stripping through oxc. needs: 2.40a
- [ ] 2.56 Debugger hooks: breakpoints, stepping and scope inspection for a
  host (the protocol comes in Phase 4). needs: 2.3
- [ ] 2.57 FerroJS compiled to WebAssembly as a build target.
- [ ] 2.58 Spec-generated built-ins: try ECMA-262's pseudocode on one
  finished built-in and compare; decide whether to go on (`docs/PLAN.md`).
- [ ] 2.59 Intl (6,788 runs, reported separately): scope and split.
  needs: 2.4
- [ ] 2.60 The last failures: group whatever still fails by cause and file
  a task for each group, until the gate is met. needs: 2.4

## Phase 3 onward

See `docs/PLAN.md` (phased roadmap, adoption features). Broken down by the
monthly review when Phase 2 nears its gate.
