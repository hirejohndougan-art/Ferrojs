# Decision log

The decision log for FerroJS.

Every major choice, what was rejected and why. Read this at the start of every
work session. Newest decisions are added at the bottom; a changed decision gets
a new entry that supersedes the old one rather than an edit.

Status: since D-012 (2026-11-19) development is fully automated, so each
autopilot run accepts the decisions it makes: **Accepted (autopilot, date)**.

---

## D-001 Value representation: NaN-boxing
- **Status:** Accepted (2026-11-19, under D-012)
- **Choice:** every value is 64 bits. Doubles are stored as-is, with all NaNs
  folded into one canonical NaN. Other kinds live in the top of the negative
  NaN space (tags 0xFFF9 to 0xFFFF); heap references carry a 32-bit offset.
- **Rejected:** pointer tagging (V8 style). It boxes doubles on the heap,
  costing allocations in numeric code.
- **Why:** no allocation for doubles; used by JavaScriptCore and SpiderMonkey;
  fits 32-bit heap offsets (D-002) with room to spare.
- **Implemented:** `crates/ferrojs-value`.

## D-002 Heap and references: 4 GB cage, 32-bit offsets
- **Status:** Accepted (2026-11-19, under D-012)
- **Choice:** each engine instance reserves one heap region (4 GB by default).
  References are 32-bit offsets into it, never raw pointers.
- **Rejected:** index-based heap (extra indirection on every access); raw
  64-bit pointers (no sandbox, bigger objects).
- **Why:** sandbox, smaller objects and speed from one design. Same trade-off
  as V8's pointer compression. Large-heap mode can come later.

## D-003 Optimizing tier: Warp-style, fed by shared inline caches
- **Status:** Accepted (2026-11-19, under D-012)
- **Choice:** each bytecode op is defined once and generated into every tier.
  Inline caches record fast paths in one shared format (SpiderMonkey's CacheIR
  model) that feeds an SSA optimizer.
- **Rejected:** Truffle-style partial evaluation (heavy, hard to debug);
  separate type inference (SpiderMonkey removed theirs for Warp).

## D-004 Unsafe code boundary
- **Status:** Accepted (2026-11-19, under D-012)
- **Choice:** `unsafe` is allowed only in `ferrojs-core`. The workspace forbids it
  everywhere else (`unsafe_code = "forbid"` in the root `Cargo.toml`). Every
  `unsafe` block carries a `// SAFETY:` comment.
- **Why:** keeps the code that needs auditing small and easy to find.

## D-005 Value equality in Rust is bit equality
- **Status:** Accepted (2026-11-19, under D-012)
- **Choice:** `Value`'s `PartialEq` compares encodings only. JavaScript `==`,
  `===` and SameValue are runtime functions, never Rust operators.
- **Why:** prevents a whole class of subtle bugs where Rust code silently uses
  the wrong JS equality (e.g. NaN and -0 cases).

## D-006 Untrusted bits are decoded with a checked constructor
- **Status:** Accepted (2026-11-19, under D-012)
- **Choice:** values read from cache files or any outside source go through
  `Value::from_bits_checked`, which rejects encodings the engine never produces.
- **Why:** supports the plan's rule that cache files are untrusted input.

## D-007 Interrupt checks in every tier
- **Status:** Accepted (2026-11-19, under D-012)
- **Choice:** the interpreter loop and every JIT loop back-edge and function
  entry check an interrupt flag.
- **Why:** CPU time limits, script termination and the debugger must work in
  every tier. Retrofitting this into JIT code later is painful.

## D-008 All nondeterminism goes through host hooks
- **Status:** Accepted (2026-11-19, under D-012)
- **Choice:** `Math.random`, clocks (`Date.now`, `performance.now`) and job
  ordering are supplied by the embedder through hooks, with sensible defaults.
- **Why:** makes deterministic mode a configuration, not a retrofit, and keeps
  tests reproducible.

## D-009 Snapshot-friendly heap
- **Status:** Accepted (2026-11-19, under D-012)
- **Choice:** nothing in the heap stores raw machine addresses; references are
  cage offsets (D-002), and native function pointers are stored as indexes into
  a registered table.
- **Why:** a saved heap can be restored in milliseconds without rewriting
  pointers, enabling startup snapshots.

## D-010 WebAssembly compiled by Cranelift
- **Status:** Accepted (2026-11-19, under D-012)
- **Choice:** Wasm modules are validated with `wasmparser` and compiled with
  Cranelift (the Wasmtime pipeline). FerroJS owns the JS API and Wasm memory.
- **Why:** proven in production; Wasm's fixed types make a fast compiler
  enough; stays 100% Rust.

## D-011 Test262 runner design
- **Status:** Accepted (2026-11-19, under D-012)
- **Choice:** our own runner (`crates/ferrojs-test262`) that follows Test262's
  INTERPRETING.md exactly. Engines only report what happened (error, phase,
  printed output); one shared judge decides pass or fail. Test262 is pinned to
  a commit (`tools/test262-commit.txt`) and a baseline of passing runs
  (`conformance/test262-baseline.txt`) gates every change: a test that passed
  before must keep passing.
- **Host settings:** the main agent can block (`CanBlock = true`, like Node and
  shells), so the 2 `CanBlockIsFalse` tests are skipped. `intl402` runs but is
  reported separately, matching the accuracy scope.
- **Reference engine:** Node.js runs through the same runner via a small driver
  (fresh realm per test, phases reported separately). It proves the runner is
  correct and is the first engine for differential testing.
- **Rejected:** the npm `test262-harness` tool (adds a Node dependency to the
  core gate and doesn't report phases from our engine); unpinned Test262 (new
  upstream tests would change our numbers by surprise).

## D-012 Fully autonomous development
- **Status:** Accepted (2026-11-19, chosen by John)
- **Choice:** FerroJS is built by scheduled Claude sessions about three times
  a day, with no human approval step. Each run follows `docs/AUTOPILOT.md`:
  one task from `docs/ROADMAP.md`, its own decisions logged here as
  Accepted, the full gate before merging, and an independent review by a
  separate Claude subagent for risky code (core, `unsafe`, GC, JIT). All
  earlier Proposed decisions are accepted under this entry. John can read
  progress in `docs/PROGRESS.md` and the weekly reports, but nothing waits
  on him.
- **Rejected:** human approval of decisions and risky code (John chose full
  automation); a local LLM doing part of the work (too weak for this
  engine on available hardware).
- **Why:** keeps the project moving continuously. Human review is replaced
  by automatic checks (Test262 baseline, differential testing, fuzzing,
  Miri, benchmarks) plus independent review and a monthly course check.

## D-013 Differential testing against Node.js
- **Status:** Accepted (autopilot, 2026-11-19)
- **Choice:** a `ferrojs-diff` crate with a `jsdiff` tool runs every `.js`
  file in `tests/diff/` on FerroJS and on Node.js, reusing the Test262
  runner's `Engine` trait and Node driver (fresh realm per file, Test262's
  one-argument `print`). Files run once as raw, non-module scripts. It
  compares the printed lines exactly and the uncaught error by constructor
  name and phase. Error messages are not compared. `Unsupported` counts as
  skipped; a crash or timeout on either side is a difference. The gate runs
  it twice: FerroJS vs Node, and Node vs a second Node process (checks the
  harness and that every corpus file is deterministic). Only files under
  `tests/diff/errors/` may end with an uncaught error; a test enforces it so
  a file that breaks early (e.g. uses a host API the realm lacks) can't
  silently test less.
- **Rejected:** stored expected-output files (they go stale and hide
  reference changes; Node is the oracle, as the plan says); comparing error
  messages (implementation-defined, would only produce noise); running the
  corpus as modules or with the Test262 harness (keeps files plain JS that
  any engine can run).
- **Why:** catches behaviour bugs Test262 doesn't assert on (output order,
  number formatting, job ordering) and gives every bug fix a cheap place
  for a regression test.

## D-014 Fuzzing with libFuzzer, smoke-run on stable Rust
- **Status:** Accepted (autopilot, 2026-11-19)
- **Choice:** fuzz targets live in a `fuzz/` crate laid out for `cargo-fuzz`
  (libfuzzer-sys, own `[workspace]`, excluded from the main one).
  `tools/fuzz.sh` builds them on **stable** Rust with the same
  SanitizerCoverage flags cargo-fuzz passes (minus the sanitizer), with
  debug assertions and overflow checks on, and an explicit `--target` so
  build scripts aren't instrumented. The gate runs `tools/fuzz.sh smoke`:
  each target 10 s from an empty corpus. Long runs use `tools/fuzz.sh run
  <target>` (persistent corpus in git-ignored `fuzz/corpus/`) or nightly
  `cargo fuzz` for AddressSanitizer. Targets check properties, not just
  "doesn't crash": the first two show `Value::from_bits_checked` accepts
  exactly the encodings the constructors produce.
- **Rejected:** requiring nightly + cargo-fuzz in the gate (not installable
  in every run environment, and a toolchain drift risk; ASan adds little
  while only safe code is fuzzed — revisit when `ferrojs-core` has
  `unsafe`); a home-made random-input loop (no coverage guidance, and
  libFuzzer's compare tracing finds the tag constants in milliseconds);
  checking a seed corpus into git (empty start is fast for now; add seeds
  once a target needs them, e.g. JS source for the parser).
- **Why:** coverage-guided fuzzing in every merge, with no extra toolchain.

## D-015 Instruction-count benchmarks with gungraun
- **Status:** Accepted (autopilot, 2026-11-19)
- **Choice:** benchmarks live in a `ferrojs-bench` crate and run under
  Valgrind's Callgrind through **gungraun** 0.20 (the renamed successor of
  `iai-callgrind`, which the plan names), pinned with `=` because the
  separately installed `gungraun-runner` must match. The metric is total
  instructions (`Ir`) per benchmark. `conformance/bench-baseline.txt`
  stores one count per benchmark plus the rustc and Valgrind versions;
  the `benchcheck` tool fails on a rise over 3% or a missing benchmark.
  Counts from another toolchain aren't comparable, so on a mismatch
  `tools/bench.sh` measures `origin/main` in a temporary worktree with the
  current toolchain and compares against that (CI always takes this path
  when its rustc differs). Benchmark inputs are generated deterministically
  (fixed-seed xorshift), never from host randomness.
- **Rejected:** wall-clock timing in the gate (noisy on shared CI; kept for
  the planned nightly timing runs); gungraun's own saved baselines in
  `target/` (not committed, so lost between runs); pinning the whole
  project's toolchain just for stable counts (the main-vs-branch fallback
  handles drift without that).
- **Why:** deterministic counts let a 3% threshold catch real regressions
  without flaky failures, from the first micro-benchmark on.

## D-016 Miri on ferrojs-core, locally or in CI
- **Status:** Accepted (autopilot, 2026-11-19)
- **Choice:** `tools/miri.sh` runs `cargo +nightly miri test -p ferrojs-core`
  with `-Zmiri-strict-provenance -Zmiri-symbolic-alignment-check`, and
  checks that a `cfg(miri)`-only canary test ran so a non-Miri run can't
  pass as one. The CI `miri` job always runs it (nightly + miri component,
  `FERROJS_MIRI_REQUIRED=1`). Autopilot environments that can't download
  nightly (the cloud sandbox blocks static.rust-lang.org) skip it only when
  `ferrojs-core` is unchanged; a core change must wait for the CI `miri`
  job on its pushed branch before merging. Code in `ferrojs-core` that
  Miri can't run (e.g. `mmap` for the 4 GB cage reservation) gets a
  `cfg(miri)` path with the same interface over a small `std::alloc`
  region, so the logic on top is still checked.
- **Rejected:** Miri over the whole workspace (everything else forbids
  `unsafe`; Miri would only slow the gate); default (permissive) provenance
  (the cage's offset-based references are exactly where int-to-pointer
  casts would creep in); skipping Miri whenever nightly is missing (would
  let unchecked `unsafe` merge).
- **Why:** catches undefined behaviour in the only crate allowed to have
  it, from the first `unsafe` block on (D-004).

## D-017 Progress dashboard regenerated by script, weekly
- **Status:** Accepted (autopilot, 2026-11-20)
- **Choice:** `tools/dashboard.sh` runs the full Test262 suite on FerroJS
  with `--out`, then the `dashboard` binary (in `ferrojs-test262`) turns
  that JSON report plus `conformance/bench-baseline.txt` into
  `docs/reports/dashboard.md`: totals, per top-level directory, per
  second-level directory (files directly under a top-level directory, like
  `harness/*.js`, count under it), and benchmark instruction counts. The
  page is labelled with the FerroJS revision, not a timestamp, so it only
  changes when results or code change. Weekly report runs regenerate and
  commit it; any run may. It is not a gate step.
- **Rejected:** regenerating it on every run (a second full Test262 pass
  and a noisy diff in every commit for numbers that are already in the
  baseline files); a shell/Python script parsing the terminal summary
  (fragile, untested; the Rust binary reuses the report types and the
  benchmark baseline parser and has unit tests); storing per-run history in
  the page (PROGRESS.md and the weekly reports already hold the trend).
- **Why:** gives John and the weekly report one place to see conformance
  by area and benchmark numbers, built from the same files the gate checks.

## D-018 Parser: oxc, pinned, plus our own early-error pass
- **Status:** Accepted (autopilot, 2026-11-20)
- **Choice:** `ferrojs-compiler` parses with `oxc_parser` and builds scopes
  and symbols with `oxc_semantic` (with its syntax-error checks on). Our
  own early-error pass runs after it and covers whatever Test262's negative
  syntax tests show oxc misses. The compiler reads the oxc AST directly; no
  AST of our own. oxc is pinned with `=` to the newest release whose
  `rust-version` the gate's toolchain meets (0.150.x needs 1.96; 0.159
  needs 1.98, newer than the sandbox's 1.97), and the workspace
  `rust-version` is raised to match. Upgrades are their own task and
  re-run the full gate.
- **Rejected:** Boa's parser (kept as the plan's fallback if oxc's
  early-error gap proves large); swc (larger API surface, fewer early
  errors); writing our own parser now (months of work the plan reserves
  for built-ins and the JIT); unpinned oxc (0.x releases break the API
  often).
- **Why:** oxc is MIT, fast, maintained, and its semantic pass already does
  scope analysis we need for register allocation (ARCHITECTURE.md §8).

## D-019 Bytecode format: register-based, variable-width operands
- **Status:** Accepted (autopilot, 2026-11-20)
- **Choice:** three-address register bytecode with no accumulator. One
  opcode byte; operands 1 byte by default, 2 or 4 after a `Wide` /
  `ExtraWide` prefix; little-endian. Operand kinds `Reg`, `Imm`, `Const`,
  `Ic`, `Label` (relative), `Count`, `EnvSlot`. Bytecode is an immutable
  heap cell owned by a `FunctionTemplate` (snapshot-friendly, D-009).
  Loop back-edges use `JumpLoop`, the op that checks interrupts (D-007).
  All bytecode passes a verifier before running when it comes from a
  cache, and in debug builds and tests always. Details: ARCHITECTURE.md §4.
- **Rejected:** an accumulator machine (V8 Ignition: smaller code, but
  every op has an implicit operand, which complicates copy-and-patch
  stencils and SSA building); fixed-width 32-bit instructions (Lua: simple
  decode but wasteful and caps register counts at 255 or forces awkward
  extension ops); stack bytecode (more instructions per expression, and
  the plan names register bytecode).
- **Why:** fewer instructions than a stack machine, explicit operands for
  every tier, compact common case.

## D-020 Op definitions: one declarative X-macro, handlers generic over a context
- **Status:** Accepted (autopilot, 2026-11-20)
- **Choice:** every op is defined once in `ferrojs-bytecode/src/ops.rs` in
  a single `macro_rules!` X-macro: name, operands with kinds, flags
  (`may_throw`, `may_gc`, `has_ic`, jump/terminator), doc, and a handler
  body generic over an `OpCtx` trait. The macro generates the opcode enum,
  encoder, decoder, disassembler, verifier table, metadata, and the
  interpreter dispatch; Phase 3 instantiates the same handler bodies as
  copy-and-patch stencils; Phase 5 adds optional `lower` clauses. Handlers
  hold only the fast path and call named runtime functions for the rest.
  The interpreter is a `loop { match }` in safe Rust for now.
- **Rejected:** a procedural macro crate (needs `syn`, slower builds,
  harder for later runs to debug; revisit only if `macro_rules!` can't
  express something, with a decision); a build-script code generator
  reading a separate op table file (the definitions would stop being
  ordinary Rust that rust-analyzer and rustc check in place); writing the
  interpreter and JIT by hand separately (tiers would drift apart).
- **Why:** the plan's "single op definitions" rule, in the simplest form
  that covers all planned tiers.

## D-021 Frames: one shared layout on an index-linked frame stack; proper tail calls
- **Status:** Accepted (autopilot, 2026-11-20)
- **Choice:** one frame stack per engine instance, a fixed reservation of
  64-bit slots outside the heap cage (default 1 Mi slots), frames linked by
  slot index. Layout: 8 header slots (callee, this, new.target,
  environment as Values; caller fp, return pc, return info, argc as raw
  words), then registers with parameters first, then extra arguments.
  Every register always holds a valid Value (filled with `undefined` at
  entry), so frames are scanned precisely without stack maps. Calls copy
  arguments into the new frame. Interpreter, native and baseline-JIT
  frames share the layout. Strict-mode tail calls (`TailCall` ops)
  overwrite the current frame in place, keeping its return linkage, so the
  stack never grows; elided frames are absent from `Error.stack`.
  Generators save and restore their frame's Value slots in their heap
  object. Details: ARCHITECTURE.md §3.
- **Rejected:** overlapping caller/callee register windows (LuaJIT style:
  saves a copy but makes missing/extra argument handling and in-place tail
  calls messy); reversed argument order below `fp` (V8 style: needs
  argument adaptation for under-application); using the Rust stack for JS
  frames (no proper tail calls, no generator frame copying, deep
  recursion overflows the native stack); shadow-stack trampolines for tail
  calls only in some tiers (tiers would disagree).
- **Why:** proper tail calls are the plan's named hardest accuracy item;
  a simple fixed-offset layout makes them, generators, precise scanning
  and the shared interpreter/baseline layout cheap.

## D-022 Heap layout: byte offsets, size-class chunks, side mark bitmaps
- **Status:** Accepted (autopilot, 2026-11-20)
- **Choice:** the 4 GB cage (D-002) is reserved `PROT_NONE` with a 64 KB
  trailing guard; the low 64 KB is never committed (offset 0 is null).
  References are 8-byte-aligned byte offsets. The cage is split into
  256 KB chunks: small-object chunks per size class (16 B up to 8 KB,
  about 1.5× steps) with bump allocation then free lists after sweeping,
  and large-object chunk runs. Mark bits are in a per-chunk side bitmap.
  Every cell starts with an 8-byte header: `CellKind` byte, flags byte,
  16 kind-specific bits, and a 32-bit Shape offset for objects. Cells
  hold no raw addresses and no Rust-owned collections. Details:
  ARCHITECTURE.md §5.
- **Rejected:** mark bits in headers (more memory touched by sweep, races
  with later concurrent marking, GC state inside snapshots); scaled
  offsets now (byte offsets are simpler while the cage is 4 GB; the free
  low 3 bits keep a 32 GB mode open); a single free-list allocator
  without size classes (fragmentation and slow allocation).
- **Why:** fast allocation now, and a layout the Phase 5 nursery and
  compactor can slot into.

## D-023 GC interface: borrow-checked unrooted handles plus scoped roots
- **Status:** Accepted (autopilot, 2026-11-20)
- **Choice:** collection may happen at any allocation or any call that can
  run JavaScript; such functions take `&mut Cx`. Unrooted handles
  (`Gc<'a, T>`, `JsValue<'a>`) are `Copy` and borrow a `NoGc<'a>` token
  from `Cx`, so the borrow checker rejects holding one across anything
  that may collect. May-collect functions return `#[must_use] Unbound<T>`,
  usable only through `.bind(cx.nogc())`. Values kept across a collection
  are rooted on a scoped handle stack (`Root<'s, T>`) or in a global root
  table (`Global<T>`). All reference writes into cells go through a
  write-barrier API in `ferrojs-core` (empty in Phase 1). Phase 1
  collector: precise, stop-the-world, non-moving mark-sweep, with GC
  stress (collect on every allocation), a debug heap verifier and
  poisoned freed cells. Details: ARCHITECTURE.md §6.
- **Rejected:** pure gc-arena (collection only between `mutate` calls:
  every built-in that can call user code, i.e. almost all of them via
  ToPrimitive, would have to be a resumable state machine); runtime-checked
  rooting with reference-counted roots (Boa style: rooting mistakes become
  runtime bugs, and counted roots block moving); conservative stack
  scanning (can't move objects it finds, defeats Phase 5).
- **Why:** keeps the plan's compile-time rooting goal and makes moving
  collection possible later without changing any caller. The known hole
  (an `Unbound` stored instead of bound) is caught by stress mode.

## D-024 Shapes with prototype, and CacheIR-format inline caches
- **Status:** Accepted (autopilot, 2026-11-20)
- **Choice:** hidden-class `Shape` cells form transition trees and carry
  the prototype, so one shape check covers layout and prototype. Objects
  have inline slots (default 4), out-of-line slots, and a separate elements
  store (packed, holey, sparse). Dictionary mode on non-last delete,
  more than 128 properties or attribute changes. Inline caches live in a
  per-function feedback vector (Uninit, Mono, Poly ≤ 4, Mega); a stub is a
  small CacheIR program plus a side array of stub fields, so stub code is
  shared and compiled once; the interpreter runs stubs with a CacheIR
  interpreter and a fast path for shape-guarded slot loads. Megamorphic
  sites use a per-engine (shape, key) cache. Details: ARCHITECTURE.md §7.
- **Rejected:** prototype outside the shape (prototype-chain ICs would
  need a second guard per level); per-tier IC formats (contradicts D-003);
  self-modifying patched IC code in the interpreter (needs executable
  memory before Phase 3).
- **Why:** follows D-003; one IC format for the interpreter, baseline JIT
  and Warp.

## D-025 Withdrawn
- **Status:** Withdrawn (2026-11-20). A goal of beating V8's peak speed was
  set and reverted the same night; the goal stays competitive with V8.

## D-026 Dependency checks and CI minutes
- **Status:** Accepted (2026-11-20, requested by John)
- **Choice:** `cargo-deny` joins the gate and CI (`deny.toml`,
  `tools/deny.sh`): MIT-compatible licenses only, no known vulnerabilities
  or yanked crates, crates only from crates.io. CI runs the build and tests
  on Linux for every push; macOS and Windows run weekly (Sunday) and on
  demand; a newer push cancels the older run on the same branch.
- **Rejected:** keeping three platforms on every push (uses GitHub Actions
  minutes fast while the repo is private, and macOS minutes count about ten
  times as much); making the repo public (John wants it private for now).
- **Why:** runs add dependencies on their own, so licenses and advisories
  must be checked automatically; and CI must not quietly stop when Actions
  minutes run out. Revisit platform frequency if the repo goes public.

## D-027 Cage memory backends and checked access
- **Status:** Accepted (autopilot, 2026-11-20)
- **Choice:** the cage (D-002, D-022) reserves address space with `mmap`
  (`PROT_NONE`, `MAP_NORESERVE` on Linux) through `libc` on Unix and with
  `VirtualAlloc(MEM_RESERVE)` through `windows-sys` on Windows; chunks are
  committed with `mprotect` / `MEM_COMMIT`. Under Miri, and on platforms
  with neither, the reservation is a zeroed `std::alloc` block (no guard
  pages; Miri's default cage is 8 chunks). Chunk 0 is never committed, so
  the low 64 KB null region is the whole first chunk. The facts safety
  relies on (base, size, committed-chunk bitmap) live in the Rust `Cage`
  struct, never inside the cage, and every access from safe code goes
  through checked accessors (bounds, commitment, alignment; reads `&self`,
  writes `&mut self`; `Cage` is neither `Send` nor `Sync`). The cage size
  is a parameter (4 GB default); code that skips checks must require
  `Cage::is_full_size`. Until 1.3, `Heap` bump-allocates cells of every
  size in shared chunks; cells over 8 KB get a chunk run; every chunk
  starts with a 4,160-byte header (kind word plus room for the mark
  bitmap).
- **Rejected:** `rustix` or `memmap2` (more code than three calls need;
  `memmap2` can't reserve without committing); handing out `&mut Cage`
  from `Heap` (lets callers commit chunks or swap cages behind the
  allocator); metadata in chunk headers as the source of truth (a stray
  write into the cage could then defeat the checks); a fast path for
  single-chunk accesses (measured 16% slower in the bump benchmark).
- **Why:** three system calls per platform, a sandbox whose checks can't be
  corrupted from inside, and tests that run unchanged under Miri.

## D-028 Phase 1 collector: Rust-side free lists, `Trace` callback, freed-kind byte
- **Status:** Accepted (autopilot, 2026-11-20)
- **Choice:** task 1.3 is split: 1.3a is the collector core, 1.3b the
  branded handles (D-023) on top. The collector (`ferrojs-core::heap`)
  allocates small cells from per-size-class chunks (D-022) with free
  lists kept as Rust `Vec`s, and large cells from chunk runs; empty
  chunks go to a free-chunk pool and are zeroed when reused. Mark bits are
  the side bitmap in each chunk header; marking uses an explicit stack.
  Cell layouts stay outside the core: `collect(roots, &impl Trace)` asks
  the caller for each cell's references, and any reference that isn't
  null or the start of a live cell panics. A freed cell's kind byte
  becomes `0xff` (`FREED_KIND`, reserved); `HeapOptions` turns on
  poisoning and the heap verifier after every collection (default on in
  debug builds). A collection is due after allocating max(1 MB, live
  bytes) since the last one; the heap never collects by itself, the
  caller (1.3b's `Cx`) decides. Writes through `Heap` are always kept out
  of chunk headers (mark bits) and unallocated memory; with the verifier
  on they must also land inside one live cell. A collection that panicked
  part-way is cleaned up at the next one.
  Bump allocation got slower in the instruction-count benchmark: the
  size-class lookup, the free-list check, the GC accounting and the write
  check (the baseline was reset for it; the old number came from a setup
  that warmed one size class, the new one warms four).
- **Accepted costs:** whether a small cell is freed is read from its kind
  byte in the cage, so cell layouts must never use `0xff` as a kind (1.3b's
  `cells!` table asserts it), and a stray raw write could flip a cell's
  state; writes through `Heap` are checked, and 1.3b's handles remove
  stale references, so the cheaper representation is kept for now. Free
  lists cost 4 bytes of Rust memory per free cell (a per-chunk free bitmap
  can replace them if that matters). Each size class keeps its current
  bump chunk even when empty, up to 19 chunks (4.75 MB).
- **Rejected:** intrusive free lists inside freed cells (the collector
  would trust data in the cage, against D-027, and poisoning would erase
  them); a per-chunk "used" field updated on every allocation (measured
  slower than per-class bump arrays); mark bits in a Rust-side table
  (D-022 puts them in the chunk header so a later concurrent marker and
  snapshots see one layout); one shared bump chunk for all sizes (D-022's
  size classes keep sweeping simple and fragmentation low).
- **Why:** a correct, checkable collector now, with no new `unsafe`, and
  the cell-layout knowledge left to the `cells!` table that will own it.

## D-029 Sunday marathon run
- **Status:** Accepted (2026-11-20, requested by John)
- **Choice:** besides the three nightly one-task runs, a weekly run starts
  Sunday around 10 PM Central and keeps taking tasks, one after another,
  until it runs out of usage or work. Each task still goes through the
  full procedure (claim, gate, review, CI Miri, merge, record) before the
  next starts, and the run pushes after every meaningful step because it
  can end without warning. Claims keep it from colliding with the Monday
  1 AM run.
- **Rejected:** keeping only one task per run (John wants faster progress);
  batching several tasks into one merge (harder to review and to undo).
- **Why:** more progress per week without loosening any check. It uses
  more of John's usage on Sunday nights, which he chose knowingly.

## D-030 Branded handles: writes through the shared token, roots through scopes
- **Status:** Accepted (autopilot, 2026-11-21)
- **Choice:** task 1.3b implements D-023 in `ferrojs-core::gc`. `Cx` owns
  the `Heap`, a boxed `Trace`, the handle stack and the global table.
  `Cx::alloc` and `Cx::collect` take `&mut Cx`; allocation collects first
  in stress mode (`CxOptions::gc_stress`, default from
  `FERROJS_GC_STRESS=1`), when `Heap::wants_collection`, and once more on
  out-of-memory. Reading and writing cell fields goes through the
  `NoGc<'a>` token (a shared borrow of `Cx`), so code can write while
  holding unrooted `Gc<'a, T>` handles; for that, `Heap`'s checked
  writes take `&self`, and the cage got crate-private `store_*` writes
  through `&self` (the public `Cage` writes still take `&mut self`). This
  is sound because the cage is not `Sync` and nothing ever borrows cage
  memory: every access copies through a raw pointer from the base.
  Reference stores use `write_ref` / `write_value_bits`, which call the
  (empty) write barrier; plain `write_u*` is for data. Roots:
  `cx.scope(|s| …)` takes a closure generic over the scope lifetime
  `'s` (invariant), `s.root(h)` returns a `Copy` `Root<'s, T>` (an index
  plus the context's id) that can't leave the closure; opening a nested
  scope borrows the outer `Scope` mutably, so roots only go on the
  innermost scope, and the scope truncates the stack on exit (also on
  unwind, in `Drop`). Because `Scope` derefs mutably to `Cx`, safe code
  can `mem::swap` another context in; a scope remembers its context's id
  and panics on rooting or closing through a swapped context instead of
  truncating the wrong stack (found by the independent review). `Global<T>` shares the table through `Rc<RefCell<…>>`
  and frees its slot on drop. The handle stack and the global table are
  `RefCell`s, so rooting needs only `&Scope`. `T` in `Gc<'a, T>` is a
  type marker only; layouts are checked by `ferrojs-vm`'s `cells!`
  table. `JsValue<'a>` and rooting of values (not just cell references)
  come with the value-carrying layers (1.7, 1.8). Compile-fail tests are
  `compile_fail` doctests on `gc::RootingRules`, each with a passing
  twin, because rustdoc checks error codes only on nightly.
- **Accepted costs:** a `Gc` doesn't know its context (4 bytes), so a
  handle used with the wrong `Cx` is caught only by the checked
  accessors; `Root` and `Global` check at run time. A stale `Unbound` is
  detected by `bind` (with the verifier or stress mode on) only if its
  slot wasn't
  reused by then; generation tags could close this later if it bites.
  `RefCell` flag checks on rooting; the frame stack, not the handle
  stack, will hold most roots.
- **Rejected:** writes through `&mut Cx` (every write would first have to
  drop all live handles); a separate GC token not borrowing `Cx` (the
  Nova design: contradicts D-023's "handles borrow `Cx` shared" and lets
  `&mut Cx` code run while handles are live); `trybuild` for compile-fail
  tests (a new dependency, and slower); `RefCell<Heap>` (a flag check on
  every field access in the interpreter's hot path).
- **Why:** the borrow checker enforces the rooting rules of D-023 with no
  new `unsafe` beyond three-line `&self` stores, and moving collection
  later only changes what `Root::get` and `Global::get` read.

## D-031 Op definitions as built: per-op handlers, context trait, assembler layout
- **Status:** Accepted (autopilot, 2026-11-21)
- **Choice:** task 1.4 implements D-019/D-020 in the new `ferrojs-bytecode`
  crate. `define_ops!` (a crate-private `macro_rules!` in `define.rs`,
  invoked once in `ops.rs`) takes `Name(snake) { field: Kind, … }
  flags(…) handler(cx) { … }` per op; the snake name is written out
  because `macro_rules!` can't change case. It generates `Opcode`
  (numbered 0.. in definition order; `ALL`, `from_byte`, `info`), the
  metadata table (`OpInfo`: name, operand kinds, `Flags`, unit count),
  `operands::<Name>` structs, the decoded `Instruction` enum with
  `encode` and `for_each_operand`, the decoder, one `Assembler` method
  per op, and one generic handler function per op in `handlers` plus the
  `execute` dispatch. Encoding: prefix bytes `Wide` = 0xFE and
  `ExtraWide` = 0xFF (opcodes must stay below them, checked at compile
  time); an `EnvSlot` is two units; `Imm` and `Label` units are signed.
  A `Label` is relative to the jumping instruction's first byte,
  including its prefix. The assembler takes `AsmLabel`s and lays out at
  `finish`: every instruction starts at its narrowest width and only
  widens while a jump offset doesn't fit, so layout reaches a fixed point.
  Flags: `may_throw`, `may_gc`, `has_ic`, `jump`, `branch`, `loop_edge`,
  `terminator`. The verifier additionally requires that only `loop_edge`
  ops (today `JumpLoop`) jump backward or to themselves and that they
  never jump forward, so every loop passes an interrupt check (D-007);
  plain jumps must go strictly forward. `EnvSlot`s are checked at run
  time, not by the verifier. Handlers see the machine through the
  `OpCtx` trait: `reg`/`set`/`constant`/`note`/`throw`/
  `check_interrupt`/`env_get`/`env_set` plus named slow paths `rt_*`
  returning `Completion = Result<Value, Thrown>` (the exception is held
  by the context), and return `Flow` (`Next`, `Jump`, `Return`,
  `Throw`). `ferrojs_bytecode::testing` has a numbers-only reference
  context and dispatch loop used by tests, the `bytecode` benchmarks and
  the `bytecode_verify` fuzz target (verified random code must run on it
  without panicking). `ferrojs-value` gained `as_int32` and `as_bool`.
- **Rejected:** slow paths behind a closure (`cx.slow(dst, |rt| …)` in
  the sketch in ARCHITECTURE.md): a trait method per runtime function is
  simpler to instantiate per tier and to call from stencils; a single
  `match` with inline handler bodies (the stencil compiler needs each
  handler as its own function); fixing jump widths at emit time (forward
  jumps would all need the widest form); exporting the macro (only this
  crate defines ops).
- **Why:** everything per-op comes from one list, and the verifier's
  rules are exactly what the interpreter relies on, which the fuzz target
  checks.

---

The full set of planned decisions (GC, frames, tail calls, baseline tier,
warm starts, concurrency, platforms, parser, accuracy scope) is in the
planning document and gets logged here as each is implemented.

## D-032 Front end as built: oxc 0.158, `ferrojs-compiler`, parse-only Test262 runs
- **Status:** Accepted (autopilot, 2026-11-21)
- **Choice:** task 1.5 implements D-018 in the new `ferrojs-compiler`
  crate. `parse(&Allocator, source, Goal::{Script, Module})` runs
  `oxc_parser` (regular-expression parsing on, so pattern early errors
  are reported), then `oxc_semantic` with syntax-error checks, then our
  `early::check` pass, and returns the AST plus `Semantic` or every
  `SyntaxError` (message and byte offset). `check` is the AST-free
  convenience. All oxc crates are pinned with `=0.158.0`, the newest
  release whose `rust-version` (1.97) the sandbox toolchain meets; the
  `Allocator` is re-exported so callers need no oxc dependency. The
  crates that depend on oxc (`ferrojs-compiler`, `ferrojs-test262`,
  `ferrojs-diff`, `ferrojs-bench`) declare `rust-version = "1.97"`
  themselves; the workspace value stays 1.80 for now, because raising
  it turns on MSRV-gated clippy lints in `ferrojs-core`, which would make
  this a core change (Miri, review). Raising it is a later small task.
  The Test262 `ferrojs` engine now parses every run: an early error is
  reported as a parse-phase `SyntaxError`; a negative parse-phase test
  that parses is a **failure** (no engine behavior could still pass it);
  everything else that parses is "not run" until the interpreter lands.
  Module jobs check the prelude as a script and the body as a module.
  Result at the pinned suite: 8,699 runs pass (every negative
  parse-phase run), 7 fail.
- **Known gap:** oxc rejects call expressions as assignment targets in
  sloppy code (`f() = 1`, `for (f() in x)`, `f()++`), which the current
  spec allows as a runtime `ReferenceError` (the 7 Annex B
  `assignmenttargettype/callexpression*` failures). Fixing it means
  accepting that oxc diagnostic for a call-expression target in sloppy
  code and emitting a runtime throw; that belongs with the bytecode
  compiler (1.6), which has to handle the throw anyway.
- **Early-error pass:** empty at this pin, since oxc misses no early
  error Test262 checks. Rules are added only with a test that fails
  without them.
- **Also fixed:** the Test262 runner wrote `--write-baseline` before
  reading `--baseline`; the gate passes the same file to both, so it
  compared every run with itself and could never report a regression. It
  now reads first, never rewrites the baseline on a run with regressions,
  and keeps entries a filtered run didn't cover.
- **Rejected:** raising the workspace `rust-version` in this task (core
  lint churn, see above); reporting parse-only successes of negative
  tests as "not run" (hides parser gaps from the dashboard); our own AST
  (D-018).

## D-033 Bytecode compiler, part 1a: registers, static TDZ, shared number semantics
- **Status:** Accepted (autopilot, 2026-11-21)
- **Choice:** task 1.6 is split into 1.6a–c (roadmap). 1.6a adds
  `ferrojs_compiler::codegen`: `compile_function(&Parsed, &Function)`
  produces a `CompiledFunction` (name, `params` P, `registers` R, number
  constant pool, IC count, strict flag, code). Registers: parameters are
  `r0..rP` (a repeated sloppy-mode name binds the last one); every other
  binding owned by the function (its scope, or block scopes under it,
  but not nested functions) gets a fixed register in symbol order;
  temporaries are a stack above the locals. A plain local read uses the
  local's register directly; a left operand is copied to a temporary
  when the right side may assign. `expr_to(e, dst)` may write `dst`
  early, so assignments go straight into a local only for expressions
  that write their destination last and don't mention it. Int32
  literals use `LoadInt`; other numbers are pooled by bit pattern.
  Unresolved `undefined`, `NaN` and `Infinity` compile to constants
  (safe while `with` and direct `eval` are unsupported).
- **TDZ in 1.6a is static:** a `let`/`const` read before its
  declaration has been compiled, or any read of a function, class or
  catch binding, is rejected as unsupported rather than checked at run
  time. Within one function without closures or `switch`, textual order
  is execution order for lexical bindings, so this never accepts a TDZ
  violation. 1.6b replaces it with the marker value and run-time checks.
  Assignment to `const` is likewise unsupported until 1.6b emits the
  `TypeError`.
- **Ops added** (at the end of the list; no cache format exists yet):
  `Div Rem Exp BitAnd BitOr BitXor Shl Shr UShr` (one slow path,
  `rt_numeric(NumericOp, …)`), `GreaterThan LessEqual GreaterEqual`
  (`rt_compare(CompareOp, …)`), `ToNumber ToNumeric Negate BitNot Inc
  Dec` (`rt_unary(UnaryOp, …)`), `Equal` (`rt_loose_equal`) and
  `JumpIfNotNullish`. `!=` and `!==` are the equality op plus `Not`.
  Grouping the slow paths by an operator enum keeps `OpCtx` small; the
  fast paths stay per op. Number semantics (ToInt32, ToUint32,
  exponentiate, remainder, shifts, `-0` rules) live once in
  `ferrojs_bytecode::number` and both the fast paths and every slow path
  call them, so tiers can't disagree.
- **Toy context:** the slow paths now do ToNumber on `undefined`, `null`
  and booleans (heap values still throw), so compiled code can be
  checked against Node.js: the compiler's tests run 90-odd calls on the
  toy and compare bit-exact results with `node`.
- **Benchmark slowdown accepted:** growing the op list from 19 to 41
  ops makes the generic `decode` +10% and the toy `dispatch` loop +6% in
  instruction counts: LLVM inlines the larger generated `match`es
  differently. Tried `#[inline]` and a decoder specialized per operand
  width; both made `decode` worse. These benchmarks exercise the 1.4
  scaffolding (the toy loop and the generic decoder), not the real
  interpreter, which task 1.7 designs and benchmarks on its own; the
  baseline was rewritten in this commit.
- **Rejected:** an accumulator (D-019); allocating locals lazily
  (breaks the temporary stack); compiling a whole script before globals
  exist (top-level bindings must be global, ARCHITECTURE.md §8);
  separate `rt_*` functions per new op (a dozen near-identical trait
  methods).

## D-034 TDZ marker and run-time TDZ checks only where needed
- **Status:** Accepted (autopilot, 2026-11-21)
- **Choice:** the internal "uninitialized" marker is `TAG_OTHER` with the
  reserved kind `0xFFFF` and offset 0 (`Value::UNINITIALIZED`,
  `Kind::Uninitialized`, `is_uninitialized`). `from_bits_checked`
  rejects it, so cache input can't contain it; it is not a heap
  reference, so a GC that scans value slots by kind skips it. New ops:
  `LoadUninitialized dst`, `CheckInitialized src` (throws a
  `ReferenceError` through `rt_throw_error(ErrorKind::UninitializedBinding)`)
  and `ThrowConstAssign` (a terminator; `TypeError`). The compiler
  checks only bindings that need it: a `let`/`const` gets the marker at
  scope entry and a check at every use only if some use starts before
  its declarator ends (found by an `oxc_ast_visit` pass over the body),
  or if it is declared in a `switch` case block, where a case can jump
  past the declaration. Every other use is proven to run after
  initialization, because within one function without closures textual
  order is execution order for lexical bindings. Closures (1.6d) add
  their own rule: uses from a nested function always check unless the
  binding is initialized before the closure is created.
- **Order of checks** follows the spec: an assignment evaluates its
  right side first, then SetMutableBinding does the TDZ check
  (`ReferenceError`) and then the `const` check (`TypeError`); compound,
  logical and update assignments read (and check) the target first, and
  a short-circuiting logical assignment to a `const` doesn't throw.
- **Rejected:** checking every lexical use (a check per read in hot loops
  for no benefit); building oxc's full `AstNodes` table to get reference
  positions (memory and time for every parse, when one visitor over the
  function body suffices).

## D-035 Exceptions: forward-only handler table, inline finally
- **Status:** Accepted (autopilot, 2026-11-21)
- **Choice:** a compiled function carries `handlers: Vec<Handler>`
  (`ferrojs_bytecode::Handler { start, end, target, exception: Reg }`,
  byte offsets), innermost ranges first: entries are emitted when their
  range closes, and inner ranges close first. `verify_handlers` requires
  non-empty ranges on instruction boundaries, targets on instructions at
  or after the range end (so a throw always moves forward and every loop
  still passes `JumpLoop`'s interrupt check), and registers in range.
  `Assembler::finish_with_labels` gives label offsets to build the table.
  `try/catch`: the catch parameter's register receives the exception
  (a temporary for `catch {}`). `finally` is compiled once, inline, with
  two temporaries: a completion kind (0 normal, 1 throw, 2 return, 3+i
  the i-th `break`/`continue` routed through it) and a value; the try and
  catch blocks are covered by a handler that stores the exception in the
  value register and sets kind 1. After the finally block, compares on
  the kind rethrow, return (through the enclosing finally if any) or
  re-issue the jump (again through enclosing finallys), so every exit
  path runs each finally exactly once. Breakables record how many
  finallys were open when entered to know when a jump crosses one.
- **Termination isn't catchable:** a throw caused by the interrupt
  check (D-007) skips handlers. The toy context records it in
  `terminating`; the interpreter (1.7) must do the same.
- **Not yet:** `var` redeclaring a catch parameter (Annex B.3.4) is
  rejected as unsupported until it is handled deliberately; destructuring
  catch parameters wait for destructuring.
- **Rejected:** duplicating the finally block at every exit (code size
  grows with exits and nesting); subroutine-style `jsr`/`ret` (needs an
  indirect jump the verifier can't check); backward handler targets.

## D-036 Calls return to the dispatch loop; captured bindings in per-scope environments
- **Status:** Accepted (autopilot, 2026-11-21)
- **Choice:** task 1.6d compiles nested functions, closures and calls.
  - A `CompiledFunction` owns its nested templates (`functions`), indexed
    by a new operand kind `Func` (`Limits.functions` bounds it).
    `CreateClosure dst, func` closes over the current environment;
    `LoadClosure dst` reads the running function (a named function
    expression's own name).
  - `Call dst, callee, this, args, argc` and `TailCall callee, this,
    args, argc` return `Flow::Call(CallSite)`: the dispatch loop pushes or
    replaces the frame (ARCHITECTURE.md §3.3–3.4), never the handler. The
    verifier checks `args + argc <= R`. `this` is `undefined` until 1.6e.
  - Tail calls (D-021): `return` of a call in tail position (through
    `?:`, `&&`, `||`, `??`, `,` and parentheses) in strict code, outside
    any `try` block and outside the `catch` of a `try … finally`.
  - Environments: a binding is captured when a reference to it belongs
    to another function. Captured bindings get slots in their scope's
    environment (symbol order); every scope with such bindings pushes an
    environment on entry and pops it on normal exit; `break`/`continue`
    pop the difference statically, `return` doesn't need to (the frame
    goes), and handlers restore the environment saved by `GetEnv` at the
    `try` (`SetEnv`). `for (let …)` with captured variables uses
    `CopyEnv` for per-iteration bindings. Captured `let`/`const` are
    always TDZ-checked; uncaptured ones keep D-034's static analysis.
  - Hoisting: function declarations at function-body level are created
    at entry, after parameters are copied into the environment. Block-
    level function declarations (Annex B semantics) are unsupported.
  - The compiler refuses, rather than guesses, whenever a depth would
    cross a scope it doesn't enter, and closures may only be created
    where every environment scope up to their function is entered.
  - oxc binds a catch parameter in the catch body's block scope; the
    compiler enters that scope at the handler and binds it there.
- **Toy context:** `run_program` runs a flat table of `ToyFunction`s
  with a frame stack, closures and an environment tree, so compiled
  calls are checked against Node.js (deep recursion gives the same
  `RangeError`); `ErrorKind` gains `NotCallable` and `StackOverflow`.
- **Benchmarks:** `Flow::Call` carries no data (the loop reads the
  operands back from the decoded instruction with `CallSite::of`), so
  `Flow` stays small. Even so, growing the op list to 54 makes the
  generic `decode` +12% and the toy `dispatch` loop +29% in instruction
  counts (LLVM compiles the larger generated matches differently). Like
  D-033's, these benchmarks measure the 1.4 scaffolding; the baseline is
  rewritten here, and task 1.7 must design the real dispatch loop (for
  example decoding inside each handler instead of one generic `decode`
  plus `execute`) against its own benchmarks, so its cost doesn't grow
  with the number of ops.
- **Rejected:** handlers that recurse into the callee (Rust stack depth
  tied to JS depth, and tiers would differ); one environment per
  function holding every captured binding (wrong for per-iteration and
  block-scoped closures); boxing captured variables individually (more
  allocations, and the architecture already plans environment cells).

## D-037 Handles from raw offsets, always checked
- **Status:** Accepted (autopilot, 2026-11-23)
- **Choice:** `NoGc::handle::<T>(offset) -> Option<Gc<'a, T>>` turns a
  raw cell offset (a heap reference the interpreter holds in a register
  or a frame slot) into an unrooted handle. It returns `None` unless the
  offset is the start of a live cell, and that check runs in every
  build, not only with the heap verifier: a few loads per call, against
  a wrong offset silently reading another cell. The handle borrows the
  token like any other, so it can't be held across a collection; keeping
  the raw offset itself valid across collections is the holder's job
  (the VM makes its frame stack a root, 1.7). A freed offset is refused;
  an offset whose slot was reused is not detectable here, by design.
  Safe code only; compile-fail rule 7 in `RootingRules` covers it.
- **Rejected:** an unchecked constructor (a VM bug would read a random
  cell instead of panicking); checking only under the verifier (release
  builds would read random cells); laundering offsets through a cell
  field with `write_u32` + `read_ref` (bypasses the write barrier and the
  type-safety design); keeping register values as `Root`s (a handle-stack
  entry per register write).

## D-038 Runtime cells: strings, strong atoms, shape trees, objects
- **Status:** Accepted (autopilot, 2026-11-23)
- **Choice:** task 1.8a starts `ferrojs-vm` with the engine's cell
  layouts and a `Tracer` for them (kind byte at the start of every cell:
  1 string, 2 shape, 3 object, 4 out-of-line slots).
  - Strings: header with length in UTF-16 units, then Latin-1 bytes when
    every unit fits, else UTF-16LE. Atoms are strings flagged `ATOM` and
    interned in a Rust-side table (`Tables.atoms`, code units → `Global`).
  - Shapes (32 bytes): parent, prototype, key atom, inline slot count,
    first child and next sibling (transitions as a linked list),
    attributes and property count in the header; a property's slot is its
    shape's count minus one. Root shapes per (prototype, inline count) in
    `Tables.root_shapes`. Lookup walks the parent chain.
  - Objects: header with inline count and shape reference (high half),
    elements and out-of-line slots references, then inline values
    (default 4). Out-of-line slots grow by doubling from 4.
  - Operations: `get` (own then prototype chain), `set` (OrdinarySet for
    data properties: own non-writable or inherited non-writable refuses),
    `define` (new property with attributes, or same-attribute update),
    `own_keys` (insertion order). API functions that allocate take a
    `Scope` and `Root`s; values to store come as `RootedValue`.
- **Phase 1 simplifications, to revisit:** atoms and transition trees
  are strong (never collected while the engine lives; Phase 2/5 make
  them weak, ARCHITECTURE.md §5.4 and §7.3); no key table yet (D-060 adds one), so
  lookup is linear in the property count; attribute changes, deletion
  and dictionary mode wait for 1.8b. The first `objects/get_set`
  benchmark (about 1,500 instructions per access without inline caches)
  is the baseline the ICs will be measured against.
- **Rejected:** keeping transitions in a Rust map (pointers into the
  heap from Rust, and not snapshot-friendly, D-009); storing the shape
  in a separate header word (the architecture's layout puts it in the
  header's high half to keep objects small); per-object hash tables
  before dictionary mode is needed.

## D-039 Dictionary mode: per-object shape with an ordered entry table
- **Status:** Accepted (autopilot, 2026-11-23)
- **Choice:** task 1.8b. A dictionary shape belongs to one object: flag
  `DICT` in the shape header, prototype and inline count as usual, the
  `KEY` field pointing at a `Dict` table (cell kind 5): entries of key,
  attributes and slot in insertion order. Deleting leaves a tombstone
  that keeps its slot for the next new property; a full table is
  compacted into a new one (live entries plus free slots). Values stay in
  the object's slots, so get/set paths are the same. An object goes to
  dictionary mode when it deletes a property other than the last added
  (deleting the last steps back to the parent shape), changes a
  property's attributes, becomes non-extensible (the `NOT_EXTENSIBLE`
  flag lives in its own shape), or would pass 128 properties
  (`MAX_SHARED_PROPERTIES`). `define` follows
  ValidateAndApplyPropertyDescriptor for complete data descriptors;
  `delete` refuses non-configurable properties and clears the slot.
- **Phase 1 simplifications:** lookup in a dictionary table is linear
  (hashed since task 1.8f, D-060); objects never
  leave dictionary mode.
- **Rejected:** a non-extensible flag on shared shapes (needs extra
  transitions for a rare operation); moving values into the dictionary
  table (two value paths for get/set and the ICs); a Rust-side hash map
  per object (pointers into the heap from Rust, D-009).

## D-040 Elements: dense with hole markers, or sparse; array length in the store
- **Status:** Accepted (autopilot, 2026-11-23)
- **Choice:** task 1.8c adds `ferrojs_vm::elements`. Array-index keys
  (`0 ..= 2^32 - 2`) live in an `Elements` cell (kind 6) referenced from
  the object's elements field, apart from named properties; callers
  (interpreter, built-ins) route index keys there, and named keys never
  hold indices. Dense stores keep `capacity` values with holes as the
  internal uninitialized marker (D-034), growing by doubling; writing
  at an index of twice the capacity plus 8 or more (or 2^20 or more) turns
  the store sparse (unordered index/value entries, linear lookup) for
  good. Arrays are ordinary objects with an `ARRAY` header flag; the
  length lives in the elements header and grows past written indices;
  `set_length` truncates. Elements are plain data properties; holes and
  missing indices fall through to the prototype. Own keys are
  `elements::keys` (ascending) then `object::own_keys`.
- **Phase 1 simplifications:** no element attributes other than the
  defaults (frozen and sealed objects later), no `length` property
  object (the interpreter exposes it), no packed/holey distinction
  beyond the markers, linear sparse lookup.
- **Rejected:** indices as named properties (shape explosion for
  arrays); `undefined` for holes (indistinguishable from a stored
  `undefined`); a sorted sparse table now (insertion cost and code for
  a rare case).

## D-041 Host hooks as one embedder trait
- **Status:** Accepted (autopilot, 2026-11-23)
- **Choice:** task 1.11 implements D-008 as `ferrojs_vm::host::Host`, a
  trait object owned by the `Vm` (`Vm::with_host`; `Vm::new` uses
  `SystemHost`). Hooks: `random` (`Math.random`, `[0, 1)`), `now`
  (time value in ms), `local_offset` (LocalTZA, default 0 until the
  `Date` built-in), `monotonic_now` (timers), and `enqueue_job` /
  `next_job` for job order: the engine keeps job records (they hold heap
  references) and gives the host opaque `JobId`s. `SystemHost`: system
  clocks (whole ms for `now`), xorshift128+ seeded from the system's
  hashing entropy and the time, FIFO jobs. `DeterministicHost`: seeded
  generator, clocks starting at a fixed time and advancing a fixed step
  per reading, FIFO, for tests and the differential harness. The random
  generator returns multiples of 2^-53 (top 53 bits).
- **Rejected:** separate traits per concern (one object to pass and to
  replace is simpler for embedders); a `rand` dependency (a 20-line
  generator is enough for `Math.random`, which needn't be secure); the
  host owning the job records (it would need heap references, outside
  the GC's view).

## D-042 Scripts and globals by name
- **Status:** Accepted (autopilot, 2026-11-23)
- **Choice:** task 1.6e adds `compile_script`. A script's top-level
  bindings, and every name no scope declares, are globals reached by
  name: `LoadName`, `StoreName` (sloppy: an undeclared name becomes a
  configurable global property) and `StoreNameStrict` (ReferenceError),
  with the name in the constant pool (which now holds `Constant::Number`
  and `Constant::String`). Script code starts with `DeclareGlobal name,
  kind` for each top-level lexical name, then each var/function name
  (GlobalDeclarationInstantiation, one name at a time), creates the
  top-level functions, and initializes `let`/`const` with `InitGlobal`.
  The runtime (`OpCtx::rt_load_name` and friends) owns the global
  lexical environment and the global object: TDZ, `const`, and
  redeclaration `SyntaxError`s (lexical vs anything, var vs lexical,
  lexical vs a non-configurable global property) are its checks, so
  functions compiled separately agree with scripts loaded later.
  Top-level bindings are never captured into environments. `this`
  compiles to `LoadThis` in strict non-arrow functions; elsewhere it is
  unsupported until the global object and lexical `this` exist.
  Unresolved `undefined`, `NaN` and `Infinity` still compile to
  constants (they are non-writable, non-configurable, and a global
  `let` of those names is a redeclaration error).
- **Known deviation:** GlobalDeclarationInstantiation checks all names
  before creating any; declaring one name per op can create some
  bindings before a later clash throws. A single op over a list of
  names fixes it once the constant pool has lists.
- **Toy context:** global lexical bindings and global object properties,
  interned strings for names, `this` per frame. Script tests run several
  scripts in one context and compare the global `result` with Node.js
  running them in a fresh `vm` context.
- **Rejected:** resolving globals to slots at compile time (later
  scripts and `eval` add globals; that is an inline-cache job); treating
  top-level `let` as locals of the script function (they must be visible
  to later scripts).

## D-043 The benchmark check also fails on big drops
- **Status:** Accepted (autopilot, 2026-11-23)
- **Choice:** `objects/get_set` silently stopped measuring its work in
  the 1.11 commit (the compiler inlined the body away from the symbol
  Callgrind counts; it measured only the setup's drops: 2.36M -> 5,776
  instructions), and `--write` took the drop as a speedup. The body now
  sits in an `#[inline(never)]` function (2.36M again), and `benchcheck`
  fails when a count falls by more than 50% (`DROPPED`), with a hint to
  check the benchmark and, if the speedup is real, rewrite the baseline
  on purpose with a decision entry. This strengthens the gate; the next
  monthly review should add the rule to AUTOPILOT.md's gate notes.
- **Rejected:** a symmetric 3% band (ordinary optimizations would need a
  baseline rewrite each time).

## D-044 Strings in the compiler and the toy context
- **Status:** Accepted (autopilot, 2026-11-23)
- **Choice:** String literals and the cooked parts of template literals
  become string constants (shared with global names). Templates compile
  to the head string, then for each substitution `ToString` (new op)
  and `Add`, then the next cooked part, skipping empty parts; each
  substitution is converted before the next is evaluated, as the spec
  orders it. `typeof` is a new non-throwing `Typeof` op whose runtime
  hook returns a pre-made name (no allocation); `typeof` of a global
  name uses `TypeofName`, which gives `"undefined"` for an undeclared
  name but still throws for a binding in its TDZ. The toy context
  interns strings as Rust strings and implements `+` concatenation,
  Number::toString (shortest round-trip digits in the spec's layouts),
  StringToNumber, code-unit string comparison, loose equality and
  ToBoolean for strings; it caps strings at 2^20 code units so fuzzed
  doubling loops stay small. `Value::is_string` is added for the
  `ToString` fast path.
- **Limits:** strings with lone surrogates (`'\uD800'`) are reported as
  unsupported, because the constant pool holds UTF-8 text; it moves to
  UTF-16 (or WTF-8) when the VM's string constants arrive with 1.7.
  Tagged templates need objects (the strings array) and stay
  unsupported.
- **Rejected:** compiling templates to `Add` alone (wrong for objects
  and symbols: `+` uses ToPrimitive with the default hint and accepts
  symbols' errors differently from ToString).

## D-045 Sloppy-mode calls as assignment targets: rewrite, re-parse, validate
- **Status:** Accepted (autopilot, 2026-11-23). Closes the known gap in
  D-032.
- **Choice:** ECMA-262 gives a `CallExpression` the assignment target
  type *web-compat* in sloppy code: `f() = e`, arithmetic compound
  assignment, `++`/`--` and `for (f() in/of …)` parse, call `f`, then
  throw a `ReferenceError` before anything else runs. oxc 0.158 rejects
  them with a fatal "Cannot assign to this expression" and its AST
  can't hold such a target. The front end (`call_target` module) works
  around it: when a script's only parse error is that one, it inserts
  `[0]` after the call the error points at (which must end in `)`),
  re-parses in a scratch arena, and repeats; the final rewritten text is
  parsed once in the caller's arena. After scope analysis, every site
  must be a member expression whose object is a plain call (not
  `super()`, not optional), be the whole target of `=`, a non-logical
  compound assignment, an update or a `for`-`in`/`of` head, and be in
  sloppy code; otherwise the program gets the original `SyntaxError`
  at the call. `Parsed::call_targets` lists the sites by span end; the
  compiler evaluates the call and emits the new terminator op
  `ThrowInvalidAssignment` (`ErrorKind::InvalidAssignmentTarget`,
  `ReferenceError`). `for`-`in`/`of` heads parse but stay unsupported in
  the compiler like every `for`-`in`/`of`.
- **Offsets:** AST spans are offsets in the rewritten text. Syntax
  errors and the compiler's `Unsupported` offsets are mapped back to the
  caller's source (`Parsed::original_offset`). Anything that slices
  source text by span later (Function.prototype.toString) must slice the
  original source through that mapping. Programs without sites are not
  rewritten and pay nothing.
- **Limit:** each site costs one re-parse of the whole text, so a script
  with more than 256 sites is refused with the `SyntaxError` (a known
  deviation; real code has a handful at most).
- **Result:** the 7 Annex B `assignmenttargettype/callexpression*`
  Test262 runs no longer fail at parse (they are "not run" until the
  interpreter lands); 0 failures, 8,699 passes. Strict code, modules,
  logical assignment and destructuring targets still reject call targets
  (tests in `tests/call_targets.rs`).
- **Rejected:** patching or forking oxc (crates come only from crates.io,
  D-026, and the fork would need upkeep across pins); an AST of our own
  (D-018); parsing the call separately and splicing it in (it would miss
  the scope analysis); a same-length rewrite (none preserves the call).

## D-046 Default parameter values: argument registers, TDZ only where reachable
- **Status:** Accepted (autopilot, 2026-11-23).
- **Choice:** a function with any parameter initializer initializes its
  parameters left to right after its environment and own name are set
  up: `if (arg === undefined) arg = <initializer>`, compiled as
  `LoadUndefined; StrictEqual; JumpIfFalse` (no new op). oxc resolves
  references in initializers past the body's `var`s (to the enclosing
  scope), so the compiler needs no separate parameter scope. A parameter
  that an initializer may reach before its turn (used, read or written,
  in its own initializer or an earlier one, closures in them included)
  gets its own binding (a fresh register, or its environment slot),
  starts as the TDZ marker, and every use of it checks the marker, in
  nested functions too (`Analysis::param_tdz`). Other parameters stay
  in their argument registers, unchecked. `CompiledFunction::length` is
  the count before the first default (ExpectedArgumentCount).
- **Refused (Unsupported) for now:** a parameter that a closure in the
  parameters uses and the body redeclares with `var` or a function
  declaration (the spec gives the body a separate copy, FunctionDeclaration-
  Instantiation step 28; one symbol can't hold both); an unresolved
  `arguments` inside a non-arrow function (the arguments object is later
  work; before, it silently compiled as a global name).
- **Cost:** uses of a TDZ parameter in the body still check the marker;
  only functions whose initializers reach forward pay it.
- **Rejected:** a parameter scope plus a body copy for every function
  with defaults (an extra environment or copies for the common case);
  a dedicated `JumpIfNotUndefined` op (worth it only once benchmarks
  show default-heavy code).

## D-047 The interpreter: frame stack anchor, function and environment cells
- **Status:** Accepted (autopilot, 2026-11-23)
- **Choice:** Task 1.7 is split: 1.7b is the interpreter core
  (`ferrojs_vm::interp`), 1.7c adds strings and globals, 1.7d measures
  dispatch against the op count. The frame stack follows ARCHITECTURE.md
  §3 exactly: `Cell<u64>` slots outside the cage, 8 header slots, frames
  linked by slot index, slot 0 the pending exception. It is a GC root
  through an anchor cell (`CellKind::Stack`) held in a `Global`; the
  tracer shares the stack (`Rc`) and reports every reference in
  `0..top`. `top` always equals the end of the current frame, and a new
  frame is written completely before `top` is raised, so nothing above
  `top` is ever live. Raw header words stay below 2^48 and decode as
  doubles. Closures are `Function` cells (template index + environment;
  they become ordinary objects with 1.13); environments are `Env` cells
  (parent + slots, the TDZ marker allowed). Templates live in a Rust
  table in the `Vm` (D-009), with per-template feedback; string
  constants are atoms. Returns resume after the call instruction found
  at the saved call pc, and unwinding looks up handlers at that pc. The
  interrupt flag is an `Arc<AtomicBool>` on the `Vm`, checked at loop
  edges and calls (stack overflow is checked first, as in the toy).
  Allocation failure stops the run uncatchably (`Outcome::OutOfMemory`).
- **Testing:** every Node.js-checked function case of the compiler runs
  on the interpreter and must match the toy context, with the heap
  verifier on and again under GC stress (the cases now live in a shared
  file). Mutations of each new tracer edge (stack anchor, environment
  parent, environment slots, function environment) are each caught.
  Independent review: no GC-safety or frame bugs; its smaller findings
  (string identity in `==`, overflow before interrupt, no half-loaded
  templates, `call_template` docs) are fixed.
- **Later:** the frame stack has no write barrier; a generational or
  incremental collector must rescan the anchor at every collection.
  Every `Vm` touches its whole stack (8 MB by default) when created.
- **Merging:** the branch contains 1.7a, which changes `ferrojs-core`;
  it merges after a passing Miri run.

## D-048 Opus for core work and reviews, Sonnet for routine work, never Fable
- **Status:** Superseded by D-049 (same day). Was: Accepted (John, 2026-11-23; recorded by the autopilot). An
  owner decision, so it changes AUTOPILOT.md outside a monthly review.
- **Choice:** each run stays on Opus as the orchestrator: it picks and
  sizes tasks, makes decisions, runs the gate, merges and records, does
  the monthly review and all independent reviews, and writes core code
  itself (risky tasks, `ferrojs-core`, `unsafe`, GC and tracer, the
  interpreter's frame stack and dispatch, object and shape layouts, JIT
  and deoptimization). Routine building (built-ins, well-tested compiler
  features, tests, docs, the weekly report) goes to a Sonnet subagent,
  and the orchestrator checks the diff for weakened tests or gate checks
  and runs the gate itself before merging. The daily report task runs on
  Sonnet. The Fable model is never used. Haiku only for trivial lookups.
- **Why:** core bugs (rooting, memory layout) are silent and expensive;
  routine work is checked quickly by Test262 and the Node.js comparisons,
  so a cheaper model there saves usage without losing safety.
- **Rejected:** one model for everything (either too costly or too risky
  for core work); a cheaper orchestrator delegating core work to Opus
  (the orchestrator decides what is core and checks the result, so it
  needs the stronger model).

## D-049 Sonnet 5.5 for as long as possible; ask John before core work
- **Status:** Accepted (John, 2026-11-23; recorded by the autopilot).
  Supersedes D-048.
- **Choice:** the FerroJS autopilot, the Sunday marathon and the daily
  update run on Sonnet 5.5. Runs do routine work only and skip core work
  (the list in AUTOPILOT.md step 10a). When only core tasks are left,
  the run marks `**Needs John: a stronger model**` at the top of the
  roadmap and notifies John once; John then switches the scheduled
  tasks to Opus. The Fable model is never used.
- **Why:** John wants the cheaper model for as long as the work allows,
  and to decide himself when to switch.
- **Rejected:** a Sonnet run delegating core work to an Opus subagent on
  its own (John asked to be told, not to switch automatically).

## D-050 Strings and globals in the interpreter
- **Status:** Accepted (autopilot, 2026-11-24)
- **Choice:** (task 1.7c) String constants stay atoms; concatenation and
  ToString make flat, non-interned string cells (Latin-1 or UTF-16, as in
  `string.rs`), so strict and loose equality and the relational
  operators compare strings by code units, with a reference check first.
  No ropes yet (ARCHITECTURE.md §5.4: Phase 2); a result longer than
  2^28 units throws (a `RangeError` once error objects exist). The global
  object is an ordinary object with prototype `null` until the built-ins
  (1.13) give it `Object.prototype`; `var` and function declarations are
  writable, enumerable, non-configurable properties; implicit sloppy
  globals are ordinary `[[Set]]` (configurable) properties; and a `var`
  for a name that already exists leaves the property alone
  (CreateGlobalVarBinding; the current spec keeps no `[[VarNames]]`
  list, so a later `let` may shadow such an implicit global, as Node.js
  allows).
  The global lexical environment is an `Env` cell without a parent,
  grown by doubling and copying, with names and `const` flags in a Rust
  `HashMap` keyed by code units (keys survive a future moving GC; the
  global load paths get inline caches later). Both live in `Global`s in
  the `Vm`; `Vm::run_script` runs scripts in order against them.
  Property writes root the value and key in a short nested scope.
- **Testing:** the compiler's script cases (scripts and globals,
  strings, default parameters; moved to a shared file) run on the
  interpreter, plain and under GC stress, and must match Node.js. New
  cases: run-time strings compared with constants, `switch` on a built
  string, the implicit-global-then-`var`-then-`let` sequence (the toy
  context's `var` wrongly made the property non-configurable; fixed),
  environment growth across scripts with TDZ preserved. Mutations
  (identity-only string equality, growth without copying) are caught.
- **Known gap:** function declarations use `GlobalKind::Var`, so a
  function declared over an existing configurable property keeps it
  configurable (CreateGlobalFunctionBinding would make it
  non-configurable); only observable through a later `let` of the same
  name. Fix when the compiler gives functions their own kind.
  Declarations are checked and created one name at a time, not all
  checked first as GlobalDeclarationInstantiation requires: a script
  that fails a later check leaves its earlier bindings behind (V8 does
  the same, so the Node.js comparison can't catch it; Test262 may).
  Global lookups read only the global object's own properties, which
  is right while its prototype is `null`; 1.13 must switch LoadName,
  StoreName and typeof to HasProperty/[[Get]] when it adds
  `Object.prototype`, and must let symbols and BigInts be stored
  (`rooted` refuses `Kind::Other` today).
- **Rejected:** atoms for every run-time string (interning cost on each
  concatenation, and the atom table is strong in Phase 1: it would never
  free them); the global lexical bindings as properties of a second
  object (object slots can't hold the TDZ marker); keying the lexical
  table by atom offset (breaks when the collector moves cells).

## D-051 A run every two hours, around the clock
- **Status:** Accepted (John, 2026-11-24; recorded by the autopilot). An
  owner decision, so it changes AUTOPILOT.md outside a monthly review.
- **Choice:** the FerroJS autopilot scheduled task runs every two hours,
  all day, at 12 minutes past each odd hour Central (12 runs a day).
  Each run still does one task. The Sunday marathon and the daily
  update keep their times.
- **Why:** John asked to triple the pace; scheduled tasks can run at most
  hourly, and John picked every two hours all day.
- **Rejected:** hourly runs (more overlap between runs, which the claim
  rule handles but which wastes usage); 9 runs between 1 AM and 5 PM.

## D-052 Dispatch through a table of per-op step functions
- **Status:** Accepted (autopilot, 2026-11-25)
- **Choice:** (task 1.7d) `define_ops!` generates one step function per
  op (`steps::<op>`: read the op's narrow operands from the code, run its
  handler, return the flow and the instruction length) and a table of
  them by opcode byte (`StepTable<C>::STEPS`). `step(cx, code, pc)` makes
  one indexed call through the table; a prefix byte (wide or extra-wide
  operands) takes a cold path through `decode` + `execute`. The
  interpreter loop holds the running function's code as `Rc<[u8]>`
  (templates store it that way) and swaps it on calls, returns and
  unwinding; `Flow::Call` decodes the call instruction again for its
  `CallSite`. The toy context keeps `decode` + `execute`, so the reference
  path stays independent of the fast one.
- **Measured** (Callgrind instructions; a new `padding-ops` feature adds
  150 ops that are never run):

  | benchmark | decode+execute | +150 ops | one fused match | +150 ops | step table | +150 ops |
  | --- | ---: | ---: | ---: | ---: | ---: | ---: |
  | `interp/run.loop_with_calls` | 4,971,811 | +9.6% | 4,325,453 | +0.28% | 3,200,097 | +0.06% |
  | `interp/run.global_strings` | 5,059,159 | +2.0% | 4,871,144 | +0.11% | 4,606,668 | +0.04% |

  The table is the fastest by far and flat: with every op's code in its
  own function, adding ops doesn't change how the others compile, and
  the call costs less than the spills of one huge inlined `match`.
- **Gate:** `tools/dispatch-flat.sh` runs the interpreter benchmarks
  with and without `padding-ops` and fails if any count moves by more
  than 1%. `table_dispatch_matches_decode_and_execute` runs 2,000+ random
  verified programs (narrow, wide and extra-wide) through both paths and
  compares every flow, length, register, exception and feedback slot;
  mutations (operands read one byte off, a wrong length on the prefixed
  path) are caught. The script first runs a test that the padded build
  really has 150 more ops, so it can't pass by measuring the same binary
  twice. Independent review: no correctness, frame-switching or rooting
  problems; its two script fixes are in. Left for later: padding ops are
  trivial (a design that grows with operand-struct size would be
  under-reported), and returns still decode the call instruction once to
  find its length.
- **Later:** instruction counts aren't cycles: the table makes every op
  an indirect call, which real CPUs predict per call site. Revisit with
  wall-clock benchmarks against QuickJS (1.15); guaranteed tail calls
  (`become`) would turn the calls into threaded jumps once stable.
- **Rejected:** one fused `match` on the opcode byte that decodes and
  runs inline (13% faster than before but still a giant function); the
  old `decode` into an `Instruction` enum followed by `execute` (two
  dispatches per instruction, and the cost grows with the op count, as
  D-036 found).

## D-053 Property access before the built-ins
- **Status:** Accepted (autopilot, 2026-11-25). Task 1.7e.
- **Choice:** twelve property ops (`NewObject`, `GetNamed`, `GetKeyed`,
  `SetNamed[Strict]`, `SetKeyed[Strict]`, `DefineNamed`, `DefineKeyed`,
  `Delete[Strict]`, `In`), each a call into one `rt_*` runtime function
  that takes any primitive key and runs ToPropertyKey itself; named ops
  pass their string constant. Get, set and `in` carry an `Ic` operand
  that nothing records into yet (ICs per ARCHITECTURE.md §7.3 come with
  1.15 or Phase 3). Strictness is in the opcode, as for `StoreName`.
  In the interpreter, array-index keys go to the elements store and other
  keys to named properties as atoms: a key computed at run time is
  interned when written (atoms are never freed in Phase 1, D-038), and
  reads, `in` and `delete` of a key no atom exists for find nothing
  without allocating. Literal objects have prototype `null` until
  `Object.prototype` exists (1.13); to avoid wrong answers meanwhile, a
  read or `in` of an `Object.prototype` name (`toString`, `__proto__`, …)
  that isn't an own property, and any assignment to `__proto__`, fails
  cleanly (the unsupported throw), and `{ __proto__: v }` doesn't compile.
  Strings have `length` and their indices; other primitive and function
  bases fail until their prototypes exist. Primitive bases refuse
  assignments (a `TypeError` in strict code); null and undefined bases
  are a `TypeError` (`ErrorKind::NullishBase`, `NotAnObject`,
  `PropertyRefused`). Getters, setters, spread, optional chaining, array
  literals and `instanceof` stay unsupported.
- **Why:** nothing compiled `o.x` yet, and 1.8d, 1.9, 1.12b–e and 1.13
  all need it. One runtime function per operation keeps the toy context,
  the interpreter and later tiers in step; the IC operands now avoid an
  encoding change later.
- **Rejected:** separate named and indexed runtime paths (the key
  canonicalization would be duplicated in every tier); interning every
  computed key on reads (unbounded atom growth from lookups); returning
  `undefined` for inherited names before 1.13 (silently wrong).
- **Known gap (from the review):** with no error objects, an
  unsupported operation (`fail()`) and a real `TypeError` both throw a
  catchable `undefined`; objects now reach operators that need
  ToPrimitive (`o + ''`, `o < 1`), which throw that way until 1.13.
  Tests assert error kinds on uncaught throws for this reason.

## D-054 Host functions as owned-value closures; the `ferrojs` embedding crate and CLI
- **Status:** Accepted (autopilot, 2026-11-25). Task 1.9.
- **Choice:** a host function is a `Native` heap cell (`CellKind::Native`
  = 10, 8 bytes, header `kind | index << 32`, no references) pointing at a
  `Box<dyn FnMut(&HostValue, &[HostValue]) -> Result<HostValue,
  HostValue>>` in the `Vm`'s table. The interpreter copies `this` and the
  arguments out of the heap into owned `HostValue`s (strings as Rust
  `String`, lone surrogates lossy; objects and functions as bare
  markers), calls the closure with no heap access at all, then makes
  the result (`Ok`) or the thrown value (`Err`) a value, allocating
  strings after the call. No frame is pushed; a tail call to a host
  function returns its result from the calling frame. Objects and
  functions can't come back from the host side yet (a `TypeError`,
  new `ErrorKind::HostResult`). `Vm::define_native` installs one as a writable,
  configurable, non-enumerable global property (built-in function
  attributes, ECMA-262 §18), refused over a non-configurable `var`.
  The `ferrojs` crate wraps this as `Engine` (`run`, `register`,
  `global`, `interrupt_handle`) with an `Error` that keeps the phase
  (syntax with line and column, unsupported, uncaught with constructor
  name, terminated, out of memory). `ferrojs-cli` builds the `ferrojs`
  binary: `ferrojs file.js` or `ferrojs -e source`, `print(v)` writes
  `String(v)` to stdout, uncaught errors to stderr; exit 0, 1 (uncaught
  or syntax error), 2 (usage), 3 (unsupported). New fuzz target
  `run_script` runs arbitrary source on the real interpreter with a
  100 ms watchdog on the interrupt flag.
- **Why:** 1.10 (the real Test262 engine) and the differential harness
  need a `print` hook, and embedders need a way in. Owned values make
  host code unable to break rooting by construction, which matters more
  than the copy for host hooks; built-ins (1.13) work on the heap
  directly and don't use this path. Checking bytecode functions first
  keeps the call path at +1% on `interp/run.loop_with_calls`.
- **Rejected:** handing host functions `Gc` handles or a `Scope` (every
  embedder would have to follow the rooting rules, and a mistake is a
  use-after-free once the collector moves cells); host functions as
  bytecode templates with a special op (a frame per call for nothing);
  returning script completion values from `Engine::run` (the compiler
  doesn't track them yet; `global` reads results instead).
- **Known gaps:** engine errors carry no detail (`ReferenceError: a
  name is not defined`, not which name) until error objects (1.13);
  host functions can't call back into JavaScript; a panicking host
  function leaves the engine unusable (documented, not caught);
  `HostValue`'s `String(v)` prints every object as `[object Object]`
  and every function as a placeholder until 1.13. Re-defining a host
  function reuses its table slot.

## D-055 Accessor properties: a pair cell per property; the object model never calls code
- **Status:** Accepted (autopilot, 2026-11-25). Task 1.8d.
- **Choice:** an accessor property has the new attribute bit
  `Attrs::ACCESSOR` (8; never with `WRITABLE`) and its slot holds an
  object-tagged reference to an accessor pair cell (`CellKind::Accessor`
  = 11, 24 bytes: header, getter value, setter value, each a function or
  `undefined`; traced as two values). A pair belongs to exactly one
  property of one object, so changing only the getter or setter updates
  it in place; turning a data property into an accessor allocates a new
  pair. `object::get_own` returns a `PropertyValue` (`Data` or
  `Accessor { get, set }`); `object::get` (OrdinaryGet) returns
  `Got::Value` or `Got::Getter(f)`; `object::set` (OrdinarySet, own and
  inherited accessors found before the writable check) returns
  `SetResult::Done(bool)` or `SetResult::Setter(f)`. The caller calls the
  function with the receiver: the object model stays free of the
  interpreter, and the interpreter can push a frame for a getter instead of
  re-entering itself (D-036). `object::define_property` takes a
  `Descriptor` with every field optional and implements
  ValidateAndApplyPropertyDescriptor (ECMA-262 §10.1.6.3) in full;
  `object::define` is that with a complete data descriptor. Attribute or
  kind changes move the object to dictionary mode, as in D-039. The
  interpreter fails cleanly (the unsupported throw) wherever it meets an
  accessor until task 1.8e calls getters and setters.
- **Rejected:** two slots per accessor (getter and setter side by side:
  breaks "a property's slot is its shape's count minus one" and the
  dictionary table's one-slot entries); shared immutable pairs (every
  `defineProperty` of one half would allocate; sharing can come with
  class methods later if it pays); calling getters from inside
  `object::get` with a callback (re-entrant interpreter, and rooting
  across arbitrary code inside the object model); a distinct value tag for
  pair references (`OtherKind` is for language values; the tag is never
  seen outside accessor paths, which check the attribute first).
- **Known gaps:** accessors on indexed properties (the elements store
  has no attributes yet, D-040); the lazy key table moved to task 1.8f.

## D-056 100% of Test262 before any JIT work
- **Status:** Accepted (John, 2026-11-25; recorded at his request). An
  owner decision, so it changes PLAN.md and the roadmap outside a
  monthly review.
- **Choice:** Phase 2's gate is 100% of Test262 for the current
  ECMAScript edition, not over 95%. Phase 3 (baseline JIT and inline
  caches) starts only after that. Phase 2's progress is now the
  Test262 pass rate itself; the 3% slice that measured the last 5% is
  now the 1.0 release work, so the weights still add up.
- **Why:** John wants 100% accuracy and chose to finish it before any
  speed work.
- **Trade-off accepted:** the last few percent are the slowest, so the
  JIT starts later and the Phase 2 dates in the roadmap will likely
  slip. Final correctness was not at risk either way (the interpreter
  is always the complete implementation, AUTOPILOT.md rules).
- **Rejected:** starting the JIT at 95% and closing the gap alongside
  Phases 3–4 (the original plan).

## D-057 Functions are ordinary objects with a trailing internal word
- **Status:** Accepted (autopilot, 2026-11-25)
- **Choice:** (task 1.10a) closures and host functions are `Object`
  cells. Header bit 9 marks a closure, bit 10 a host function (bit 8 is
  already the array flag). After the inline slots comes one 8-byte
  internal word: a closure's template index (low half) and environment
  cell (high half, traced, 0 for none); a host function's index in the
  host function table. Everything in `object.rs` (properties, elements,
  dictionary mode, deletion) works on functions unchanged. The
  `Function` and `Native` cell kinds are retired (numbers reserved; the
  tracer treats them as a bug). New intrinsics, made on first use:
  `Object.prototype` (prototype `null`) and `Function.prototype` (a host
  function returning `undefined`, prototype `Object.prototype`). Object
  literals and the global object now inherit from `Object.prototype`.
  Every function gets `length` and `name` (non-writable, non-enumerable,
  configurable); constructors (`function` declarations and expressions,
  not arrows or object-literal methods) also get `prototype`
  (writable only) holding a fresh object whose `constructor` points
  back. Methods and anonymous functions or arrows in object literals
  take the key as their name.
- **Why:** Test262's own harness assigns properties to functions
  (`assert.sameValue = …`) and needs `new`, `instanceof` and
  `Test262Error.prototype`; every later built-in also hangs off function
  objects. Keeping one object layout means one property implementation.
  The internal word sits at the end so `INLINE` stays a constant for
  every object; the call path reads the header once and the word once
  (`loop_with_calls` −3% against before).
- **Rejected:** a separate property object pointed to by the function
  cell (two cells per function, and every property op would need a
  function special case); lazy `prototype` objects (V8 does it, but it
  needs a hook in every own-property operation; eager costs one
  allocation per closure creation, which no benchmark loop does yet —
  revisit when the corpus shows it); internal fields in hidden inline
  slots (the shape's slot numbering would need an offset everywhere).
- **Review:** independent review found no rooting, tracer or
  memory-safety problems. Fixed its findings: methods under computed
  keys were constructors; parenthesized anonymous functions weren't
  named; a function missing a `Function.prototype` name (`call`,
  `apply`, `bind`, …) read `undefined` instead of failing cleanly; a
  failed intrinsics allocation left a dead host-table entry; stale docs.
- **Known gaps:** named evaluation for `var f = function () {}`,
  assignments and computed keys (the name stays `""`; computed keys
  need a run-time SetFunctionName); `define_native` replacing a global
  that a script aliased to another host function (`alias = print`)
  reuses that function's table slot (from 1.9, not changed here); `Function.prototype` has no
  methods (`call`, `apply`, `bind` come with 1.13); `Object.prototype`
  has no properties, and reading its future names still fails cleanly
  as before (D-053).

## D-058 Opus 5.5 for every run and subagent (numbered D-056 when written; renumbered, D-056 was already taken)
- **Status:** Accepted (John's request, 2026-11-25). Supersedes D-049
  (and D-048).
- **Choice:** every FerroJS scheduled task (autopilot, Sunday marathon,
  daily update) and every subagent runs on Opus 5.5. Runs no longer
  skip core tasks or ask John for a stronger model; they take the next
  roadmap task in order. Independent reviews still happen as step 10 of
  `docs/AUTOPILOT.md` says. Never `fable`.
- **Rejected:** keeping Sonnet for routine work (John's call).

## D-059 Getters and setters run as calls from the property instruction
- **Status:** Accepted (autopilot, 2026-11-25). Task 1.8e.
- **Choice:** `rt_get_property` and `rt_set_property` return
  `Access` / `Result<(), Detour>`: a value, a throw, or `Detour::Call`,
  meaning the context holds a getter or setter call (callee, receiver,
  the setter's argument). The handler turns that into the new
  `Flow::Accessor`, and the dispatch loop makes the call exactly like a
  `Call` from the property instruction: a frame whose `CALL_PC` is that
  instruction (unwinding and resuming work unchanged), whose
  `RETURN_INFO` is the read's `dst` (`accessor_dst`) or the `DISCARD` bit
  (1 << 32, a number as value bits) for a setter, so `Flow::Return` drops
  the result; host functions run without a frame as for calls. The
  receiver is always the base value. Stack overflow, interrupts and proper
  tail calls inside accessors follow the call rules (D-036). Object
  literals compile `get`/`set` members to `DefineGetter` / `DefineSetter`
  (keyed: the name goes through a register), each defining one half,
  enumerable and configurable. The toy context has no accessors (its
  define fails cleanly; accessor cases run on the interpreter only).
- **Why:** no Rust recursion into the interpreter (deep getter recursion
  stays a `RangeError`, not a native stack overflow), and later tiers can
  share the protocol (a JIT exits to the same call path).
- **Rejected:** re-entering `run` from the runtime function (native
  recursion, D-036); a data-carrying `Flow` variant (makes every handler's
  result bigger on the hot path); having the handler pass `dst` to the
  runtime function (the loop already decodes the instruction for calls).
- **Known gaps:** global-name reads and writes (`LoadName`, `StoreName`,
  `typeof name`) still fail cleanly on a global accessor (none can be made
  from JavaScript until 1.13's `Object.defineProperty`); index keys can't
  be accessors (D-040); a computed accessor key runs ToPropertyKey after
  the function is created (unobservable until objects have ToPrimitive,
  1.13, which should add a ToPropertyKey op); getters and setters compile
  as plain function expressions, not methods (matters with `new`,
  `prototype` and `super`, 1.12e/1.13).

## D-060 Hashed key tables: shared along shape chains, and in dictionaries
- **Status:** Accepted (autopilot, 2026-11-25). Task 1.8f. Updates the
  "linear lookup" simplifications of D-038 and D-039.
- **Choice:** shapes grow from 32 to 40 bytes with a `TABLE` field.
  A shared shape with 8 or more properties (`TABLE_MIN`) has a key table
  (cell kind 12): the chain's keys and attributes in slot order (entry
  index = slot), then an open-addressing index of `2 * capacity` `u32`
  buckets (entry + 1, 0 empty), linear probing. A child appends its key
  to its parent's table in place when the parent's properties are the
  whole table and there is room, so a straight chain shares one table
  (capacity 16, 32, 64, 128, doubling by copy); a branch or a full table
  copies the parent's entries into a new one. A shape trusts only the
  table's first `count` entries. Smaller shapes keep the parent walk.
  Dictionary tables (D-039) get the same kind of index after their
  entries (`next_pow2(2 * capacity)` buckets; deleted entries keep key 0
  and their bucket, compaction rebuilds) and a count of free slots at
  offset 12, so adds skip the scan for free slots when there are none.
  Hashes are of key atoms' heap offsets, which needs a non-moving heap
  (true in Phase 1, as for the root shape table); a moving collector
  must rehash these tables.
- **Not lazy:** the roadmap said "lazy", but lookup runs under `NoGc` and
  can't allocate, so the table is made when a shape is created (in
  `add_property`, which can allocate), from the 8th property on.
- **Cost:** a branch at 8+ properties copies the table (272 bytes at
  capacity 16, against a 40-byte shape); tree-shaped object families pay
  O(count) per branch. `objects/get_set` −16%, interpreter benchmarks
  up to +2% (bigger shapes and the table check on adds).
- **Rejected:** a table per shape (quadratic memory on long chains); a
  Rust-side hash map (heap pointers from Rust, D-009); building tables on
  first lookup (needs allocation in read paths); a tombstone-free
  dictionary index with deletion (more code, and compaction already
  bounds the stale buckets).
- **Still linear:** reusing a deleted entry's slot scans for the first
  free one (only when the free count is non-zero).

## D-061 `new`, `new.target`, `instanceof` and sloppy `this`
- **Status:** Accepted (autopilot, 2026-11-25)
- **Choice:** (task 1.10b) three new instructions. `Construct dst,
  callee, args, argc` goes through the dispatch loop's call path:
  only closures whose template is a constructor (D-057) are accepted,
  everything else is a `TypeError` (`NotAConstructor`).
  OrdinaryCreateFromConstructor reads the closure's own `prototype` (a
  non-configurable data property, so no getter can run) and falls back
  to `Object.prototype`. The new object is written to `dst` before the
  frame is pushed and is the `this` of the new frame; `new.target` is
  the callee. The frame's return info carries a `CONSTRUCT` flag: on
  return, a value that isn't an object leaves `dst` holding the new
  object. Because tail calls keep the return info, a strict
  constructor ending in `return g()` still yields the new object when
  `g` returns a primitive. The compiler always gives `Construct` a
  fresh temporary as `dst` and moves it afterwards, so a constructor
  that throws never overwrites the target variable. `LoadNewTarget`
  reads the frame's `new.target` slot. `InstanceOf` implements
  InstanceofOperator with Function.prototype's default
  OrdinaryHasInstance (there is no Symbol.hasInstance yet): a
  non-callable right side or a non-object `prototype` is a `TypeError`
  (`BadInstanceOf`); a getter for `prototype` (only possible once
  built-in prototypes have one) fails cleanly. `LoadThisSloppy` is
  OrdinaryCallBindThis for sloppy functions: `undefined` and `null`
  become the global object; primitives fail cleanly until their
  wrapper objects exist (1.13). The compiler now allows `this` in
  sloppy functions; `this` and `new.target` in arrows and `this` at the
  top level stay unsupported.
- **Why:** Test262's harness (`sta.js`) defines `Test262Error` as a
  sloppy constructor and throws `new Test262Error(...)`; `assert.throws`
  checks the error's `constructor`. Putting the new object in the
  caller's destination register keeps it reachable for the collector
  with no extra frame slot, and survives tail calls, which replace the
  constructor's own frame.
- **Rejected:** a separate frame slot for the constructed object (the
  frame layout is fixed, ARCHITECTURE.md §3.2, and a tail call would
  overwrite it); refusing tail calls inside constructors (the compiler
  can't know which functions will be constructed).
- **Review:** independent review found nothing serious. Applied: the
  arguments are read before `dst` is written (the "fresh temporary"
  rule is the compiler's, the verifier can't check it); the CONSTRUCT
  flag is documented in ARCHITECTURE.md §3.2 (a JIT must honour it);
  tighter tests (function-local targets).
- **Known gaps:** spread arguments in `new`; derived and class
  constructors (1.12e); bound functions; `this` in arrows.
  `LoadThisSloppy` binds on every evaluation of `this`; once 1.13 makes
  a primitive `this` a wrapper object, binding must move to once per
  call (prologue or a register), or `this === this` breaks.

## D-062 Review loop with a spec-step Critic; big design changes go to John
- **Status:** Accepted (December 2026 monthly review, autopilot,
  2026-12-22). Items noted in a chat session with John on 2026-11-30
  (`docs/QUESTIONS.md`, from Confluent's Kafka-to-Rust agents); the
  last point narrows D-012 at his request.
- **Choice:** changes to `docs/AUTOPILOT.md`:
  1. The independent reviewer of step 10 (the Critic) also walks every
     changed ECMAScript algorithm step by step against the code
     (missing steps, wrong order, missing throws), flags Test262-specific
     special cases, and flags performance traps.
  2. Risky and core work loops: after fixes, a fresh reviewer looks at
     the revised diff, until a review finds nothing serious, at most 3
     rounds; still-serious findings after round 3 mean no merge and `[!]`.
  3. A new task 1.16 adds scaling benchmarks (work at size N vs 2N) that
     the existing benchmark step checks, so linear code that turns
     quadratic fails the gate even when Test262 passes.
  4. Changes to the value representation (D-001), the heap and GC design
     (D-002, D-022, D-023) or the JIT architecture (D-003) are written as
     **Proposed (needs John)**, listed in `docs/QUESTIONS.md`, and the
     task is marked `(needs John)` and skipped. Everything else stays
     fully automated (D-012).
  5. Step 2 also checks the newest CI run on `main` that ran the macOS
     and Windows jobs: the weekly runs failed on 2026-12-06, -13 and -20
     with nobody looking, because those jobs never run on a push.
- **Why:** reviews so far checked memory safety and rooting well but
  spec-step coverage only loosely, and nothing stopped a test-shaped
  shortcut. Three rounds caps the cost; only risky and core tasks pay it.
- **Rejected:** the full loop for every task (most tasks are routine and
  the single review pass has been enough); a wall-clock timing gate
  (CI timing is noisy; instruction counts at two sizes measure growth
  exactly); asking John about every decision (he chose automation).

## D-063 Basic built-ins split into nine tasks, one module each
- **Status:** Accepted (December 2026 monthly review, autopilot,
  2026-12-22)
- **Choice:** roadmap task 1.13 becomes 1.13a–i: Object, Function
  methods, Symbol, primitive wrappers and conversions (with Boolean and
  Number), String, Array (two parts), Math, JSON. Error types stay in
  1.10c. Built-ins live in `crates/ferrojs-vm/src/builtins/`, one file
  per constructor or namespace, hand-written for now (the spec-generated
  runtime comes in Phase 2 and can replace them file by file). Each
  built-in's body carries `// Step N.` comments that match the spec's
  numbered steps, so the Critic (D-062) can check them. Symbols move
  before destructuring: 1.12c (array destructuring) uses
  `Symbol.iterator`, so it now needs 1.13c.
- **Why:** the old single task was many runs of work. `interp.rs`
  (2,348 lines) and `codegen.rs` (3,148) are already the largest files;
  putting built-ins in their own modules keeps the interpreter readable.
- **Rejected:** starting the spec generator now (the plan puts it in
  Phase 2, and Phase 1's gate only needs real scripts to run);
  built-ins in `interp.rs` (it would triple in size).

## D-064 Error objects and built-in functions that work on the heap
- **Status:** Accepted (autopilot, 2026-12-22). Task 1.10c.
- **Choice:** every error the engine throws is a real error object: a
  new ordinary object with the \[\[ErrorData\]\] header flag (object
  header bit 11, `object::ERROR_DATA`), prototype
  `%NativeError.prototype%` and an own `message` (writable,
  configurable, not enumerable). `Interp::error(kind)` makes it and still
  records the `ErrorKind` for `Outcome::Threw`; `builtins::describe`
  maps each kind to its type and message. Built-in functions are host
  function objects (D-057) whose internal word has `BUILTIN_TAG`
  (bit 32) set and a `Builtin` index in the low half; they run inside the
  interpreter, on the heap, to completion without a frame, and get
  `new.target` (the callee under `new`, `undefined` for a call). This
  task adds `Error`, `EvalError`, `RangeError`, `ReferenceError`,
  `SyntaxError`, `TypeError`, `URIError` (§20.5, with
  InstallErrorCause), `Error.prototype.toString` and a minimal global
  `String()` (§22.1.1.1). The error constructors and prototypes are
  intrinsics made with `Object.prototype`; the globals are installed when
  the global object is made. Built-ins can't call script code yet:
  where the spec would (a getter, a script `toString`, OrdinaryToPrimitive
  on an ordinary object whose methods arrive with 1.13a), they fail
  cleanly. Engine errors keep fixed messages (no names in them yet).
  The embedding API's `Error::Uncaught` now carries the thrown object's
  `name` (else its constructor's name) and `message` as `String`s
  (`Vm::error_summary`), so user-thrown errors report too.
- **Benchmarks:** the interpreter benchmarks used to measure the
  one-time engine setup (`call_template` runs `prepare` first). Setup
  grew from about 50k to about 300k instructions with the intrinsics, so
  the benchmarks now call the new `Vm::init()` in their setup and
  measure only the run. Setup-free, `run.global_strings` is 3.7% slower
  (4,729,641 → 4,903,364): the global object now has 11 properties, over
  `shape::TABLE_MIN` (8), so global loads use the hashed key table
  instead of a short chain scan. Every real script will have that many
  globals once 1.13 lands, so this is the honest cost; the other
  benchmarks moved by under 0.5% setup-free. Baseline rewritten.
- **Rejected:** a separate table and cell kind for built-ins (one
  function layout keeps `typeof`, `instanceof`, properties and the tracer
  unchanged); built-ins through the owned-value host function path
  (D-054: they need object identity and allocation); lazy intrinsics (a
  check on every error throw for little gain).
- **Review:** independent review found nothing serious in the code;
  fixed its finding that the `String` constructor's future properties
  (`prototype`, `fromCharCode`, ...) read `undefined` instead of failing
  cleanly.
- **Known gaps:** a hashed lookup losing to an 11-entry scan suggests
  revisiting `TABLE_MIN` or a global-load cache; engine throws allocate
  a fresh message string each time; OrdinaryToPrimitive step 4's
  TypeError fails cleanly instead; `new String` waits for 1.13d;
  `Error.isError` and `Error.captureStackTrace` aren't there;
  `error_summary` ignores a non-string `name`.

## D-065 The Test262 runner runs FerroJS in process; a pending list for the diff corpus
- **Status:** Accepted (autopilot, 2026-12-22). Task 1.10d.
- **Choice:** the runner's `ferrojs` engine (also used by `jsdiff`) runs
  every script job on a fresh `ferrojs::Engine` (a new realm per job), on
  its own thread with a 64 MiB stack, after the front end's early-error
  check that decided negative syntax tests before (so those verdicts
  can't change). A watchdog in the calling thread sets the engine's
  interrupt flag at the timeout (`--timeout`, default 10 s, now for every
  engine) and reports `Timeout`; a panic is caught and reported as a
  crash. Host hooks: `print` (`String(msg)`, like the Node driver) and a
  minimal `$262` with `global` and an empty `agent`, made by a setup
  script as an implicit global assignment so it is configurable. Module
  jobs are "not run" until modules exist. Uncaught errors report the
  error's name (a thrown primitive gets a name that matches no error
  type), syntax errors from the compiler the parse phase, compiler
  `Unsupported` is "not run". First real baseline: 12,313 runs pass
  (+3,614).
  The diff corpus gets `tests/diff/pending.txt`, read only for
  `--engine ferrojs`: files FerroJS is known to get wrong. A listed file
  that differs is reported as pending; a listed file that matches, or a
  name not in the corpus, fails the run, so the list only shrinks.
- **Why:** running files for real is what 1.10 was for, but the corpus
  uses built-ins FerroJS doesn't have yet (`Object.is`), and before this
  task every file but one was skipped anyway, so the list compares more
  than before, never less. Threads per job are cheap next to engine
  setup (about 100 s for the whole suite on two cores) and give each job
  a known stack and a clean timeout without a shared watchdog.
- **Rejected:** treating a `ReferenceError` the reference doesn't throw
  as "not run" (it would hide real scoping bugs); editing corpus files
  to avoid missing built-ins (the corpus tests JavaScript, not FerroJS's
  gaps); worker processes for FerroJS like Node's (isolation from
  aborts, but a protocol and process start-up per job for no current
  need; revisit if a stack overflow or abort ever kills a run).
- **Known gaps:** `$262.evalScript`, `createRealm`, `detachArrayBuffer`
  and `gc` need host functions that call into JavaScript or return
  objects (D-054); async tests need Promise (1.14). Method calls on
  string primitives (`'a'.big()`) throw `undefined` until 1.13d, about
  2,300 failures. A native stack overflow would still abort the run.

## D-066 Scaling benchmarks: `_n`/`_2n` pairs with a 2.2× limit and a known list
- **Status:** Accepted (autopilot, 2026-12-22)
- **Context:** task 1.16 (D-062): performance traps that pass Test262
  (quadratic string building, quadratic growth, GC work that grows with
  data it should not touch) must fail the gate.
- **Decision:** a `scaling` benchmark group in `ferrojs-bench` runs each
  workload at size N and 2N, as benchmarks named `<workload>_n` and
  `<workload>_2n`. `benchcheck --scaling-known <file>` pairs them (any
  benchmark group may add pairs) and fails when the 2N count is more
  than 2.2× the N count, or when a pair is incomplete. The check needs
  no baseline, so it runs before the toolchain comparison. Workloads:
  string `+=` (N = 1,000), object grown by index (2,000), named
  properties added (1,000), a linked list kept live while it grows
  (30,000: every collection marks the list, so this is linear only
  while the collection threshold grows with the live set). Workloads
  known to be super-linear are listed in `conformance/scaling-known.txt`
  with the task that fixes them; a listed workload that becomes linear,
  or one that no longer runs, fails the check, so the list only shrinks
  (like `tests/diff/pending.txt`, D-065). The pairs are also ordinary
  benchmarks under the 3% regression check.
- **First numbers:** concat 3.06× (flat strings copied on every `+=`;
  listed, fixed by task 1.17), index growth 1.99×, named properties
  1.99×, live set 2.06×.
- **Why:** instruction counts are deterministic, so one pair per
  workload gives a stable ratio without curve fitting; 2.2× leaves room
  for N log N work and for the step pattern of collections (the live-set
  ratio moves with where the thresholds fall) while a quadratic path
  gives close to 4×. Sizes are large enough that the loop dominates the
  call's fixed cost (which would pull the ratio below 2 and hide a
  quadratic term).
- **Rejected:** three or more sizes with a fitted exponent (more
  Valgrind time for little gain); wall-clock timing (noisy on CI);
  choosing sizes small enough that concat passes (hides the trap the
  task exists to catch); arrays for index growth (no array literals
  until 1.12b; switch the workload then).

## D-067 Ropes for long concatenations, flattened in place on first full read
- **Status:** Accepted (autopilot, 2026-12-22)
- **Context:** task 1.17: `s += 'x'` copied the whole string every time
  (scaling ratio 3.06×, D-066).
- **Decision:** a rope is a string cell with the `ROPE` header flag
  (bit 10) and two string references, `left` (+8) and `right` (+12), in
  a 16-byte cell; the header keeps the length. `string::concat` returns
  the other side when one side is empty (so no rope has an empty half),
  a flat copy when the result is under 13 units (`MIN_ROPE`), else a
  rope. The interpreter's `+` converts the non-string side to a flat
  string first and roots both sides before allocating. Readers walk a
  rope with an explicit stack from its right end (a left-deep rope needs
  two stack entries; nothing recurses), and check that each rope's
  halves are non-empty and add up to its length, so a corrupt heap can't
  make the walk loop. `string::flatten` copies a rope once into a flat
  string and turns it into an indirection (`FLAT`, bit 11, both halves
  pointing at the copy), so later reads take one hop and the old tree
  can be collected. The interpreter flattens (best effort: on allocation
  failure the rope stays) before indexing, numeric conversion,
  relational comparison and `==` between equal-length strings; not in
  `===` (the `StrictEqual` op is not `may_gc`) nor in property-key
  conversion (the check there cost 7% on the property benchmarks; a rope
  key is walked on each use). `string::unit_at` reads one unit in place,
  so `s[i]` on a flat or flattened string is O(1) (it copied the whole
  string before). The GC tracer reports both halves.
- **Numbers:** concat ratio 1.98× (was 3.06×), concat_n 8.41M → 2.34M
  instructions; new `concat_index` workload (build, then index every
  unit) 1.99×; `global_strings` −9.7%; accessors/properties +0.9%/+1.1%
  (the extra string checks), within the 3% limit; baseline rewritten.
  20,000 appends then 20,000 indexed reads: 0.05 s (0.33 s before).
- **Known costs (accepted):** before it is flattened, a string built one
  unit at a time holds a 16-byte cell per step (plus the appended
  piece's cell), as in other engines; a loop that appends and fully
  reads the same string each step stays quadratic (as before); `===` on
  two long ropes walks and copies both each time (it can't flatten);
  a later task can compare in place without allocating.
- **Rejected:** an append buffer with shared, extensible storage
  (dependent strings sharing one buffer: more cell kinds and aliasing
  rules for the same gain on the benchmark); flattening inside readers
  (they hold `NoGc` and can't allocate); recursion in the walk (stack
  overflow on deep ropes); flattening in `key()` (benchmark cost).

## D-068 CI concurrency groups are per event, so pushes don't cancel weekly runs
- **Status:** Accepted (autopilot, 2026-12-22)
- **Context:** the `workflow_dispatch` run started after task 1.17
  (run 51181024456) ended as a failure: its macOS job was never picked
  up by a hosted runner (GitHub annotation: "not acquired by Runner of
  type hosted even after multiple attempts", macOS arm64 capacity) and
  was cancelled. All other jobs passed, Windows included. Looking into
  it showed a second, real risk: the workflow's concurrency group was
  `ci-<ref>` with `cancel-in-progress`, shared by every event, so the
  push run started in the same second was cancelled, and any autopilot
  push to `main` (every two hours) while a weekly or on-demand run is
  still queued or running cancels its slow macOS/Windows jobs.
- **Decision:** the group is `ci-<ref>-<event name>`. A newer push still
  cancels an older push run on the same branch; schedule and dispatch
  runs are only cancelled by a newer run of the same event.
- **Rejected:** dropping `cancel-in-progress` (every push would run to
  the end, wasting Actions minutes on the private repo, D-026); a
  `timeout-minutes` or retry for the macOS job (runner capacity is
  GitHub's side; re-running is enough).

## D-070 Built-ins call script code through nested entry frames
- **Status:** Accepted (autopilot, 2026-12-22). Task 1.13a (lane A,
  held for John's merge).
- **Choice:** a built-in calls a function with `Interp::call_value`: a
  closure runs in a new entry frame (no caller) pushed above everything
  on the frame stack, by a nested run of the dispatch loop that returns
  when that frame returns or throws; a built-in or host function runs
  directly. Values a built-in still needs after a call or an allocation
  are kept reachable as temporaries pushed on the frame stack
  (`push_temp`, `props::keep`); `builtins::call` drops each built-in's
  temporaries when it returns. At most 400 such calls nest (each nests
  the dispatch loop on the Rust stack); deeper is a `RangeError`, like a
  full frame stack. Built-in-to-built-in calls count too, so a
  `toString` that is `toLocaleString` ends in a `RangeError`, not a
  native stack overflow. The code is the same text as lane 1.14's
  (D-111 on `hold/1.14`), so whichever lane merges first carries it and
  the other merges without a design conflict.
  With it, OrdinaryToPrimitive, ToPropertyKey and ToString of objects,
  getters and setters in built-ins, and InstallErrorCause's getter work;
  `Error.prototype.toString` no longer needs its own recursion limit.
  This task adds `Object` (constructor, 20 functions) and
  `Object.prototype`'s six methods, the abstract operations in
  `builtins/props.rs` (property keys as indices or atoms,
  \[\[GetOwnProperty\]\], \[\[DefineOwnProperty\]\] with an array's
  `length`, OrdinarySet, To/FromPropertyDescriptor, ...), and
  `Intrinsics::array_prototype` (same text as lane 1.12b's).
- **Why:** many built-ins need to call script code (1.13b, 1.13d,
  1.13g, 1.14); a nested loop keeps the interpreter as it is, and frame
  stack temporaries reuse the collector's existing root.
- **Rejected:** continuation-style built-ins that return to the
  dispatch loop for each call (every built-in becomes a state machine);
  rooting through `Scope` handles across calls (a nested run borrows the
  scope mutably).
- **Known gaps:** ToObject of booleans, numbers and strings fails
  cleanly until wrappers exist (1.13d), except where no wrapper can be
  observed (`Object.assign` sources, `Object.defineProperties`'s
  argument, `Object.prototype.toString`'s tag); `@@toPrimitive` and
  `@@toStringTag` wait for symbols (1.13c); arrays and functions fail
  cleanly in OrdinaryToPrimitive while `Array.prototype.toString` and
  `Function.prototype.toString` are missing (they would otherwise reach
  `Object.prototype.toString`); the Annex B members of
  `Object.prototype` (`__proto__`, `__defineGetter__`, ...) and
  `Object.fromEntries` / `Object.groupBy` (iterators) are not there.
  Lookups of, and reflection on, built-in members that don't exist yet
  fail cleanly instead of answering wrongly (`builtins/unfinished.rs`):
  `Array.prototype` and `Function.prototype` methods (which would
  shadow `Object.prototype`'s), the `String` and `Object` constructors'
  missing functions, Annex B members, and the global object's missing
  standard globals in reflection (`hasOwn`, `getOwnPropertyNames`,
  ...). A bare identifier found only on the global object's prototype
  chain (`toString`) fails cleanly, since identifier lookup doesn't walk
  that chain yet; a missing standard global (`parseInt`) is still a
  `ReferenceError` as before.
- **Review:** three Critic rounds. Round 1: CreateArrayFromList and
  literals must not honour inherited elements, lookup keys interned as
  atoms (leak), immutable `Object.prototype`, ArraySetLength error order,
  unfinished names; round 2: a value not kept in `Object.values`,
  reflection on unfinished built-ins, temporaries growing with property
  count; round 3: unfinished names decided by the base instead of its
  chain, OrdinarySet missing Annex B setters, global-object reflection.
  All fixed; the round-3 fixes had no fourth review (the limit is three
  rounds). Accepted and documented: sparse stores' linear lookup, the
  400-deep nesting limit, dictionary mode after `setPrototypeOf`.

## D-071 Element attributes in sparse entries; new prototypes through dictionary mode
- **Status:** Accepted (autopilot, 2026-12-22). Task 1.13a.
- **Choice:** an element with attributes other than writable,
  enumerable and configurable turns its store sparse; each sparse entry
  keeps the attributes it lacks in its spare 32-bit word (0 is plain),
  so dense stores stay plain and unchanged. `elements::define_property`
  validates data descriptors (ValidateAndApplyPropertyDescriptor),
  `set_integrity` seals or freezes every element, `set` and `delete`
  honour the attributes, and `set_length` follows ArraySetLength (stops
  above a non-configurable element; a `LENGTH_READONLY` header flag for
  a non-writable `length`, kept when the store is replaced). Accessor
  elements don't exist yet: defining one fails cleanly. `set` checks
  inherited non-writable elements (OrdinarySetWithOwnDescriptor) only
  once any non-writable element has been made in the process (a hint
  that only turns on), which keeps appends as fast as before.
  `object::set_prototype` moves the object to dictionary mode and writes
  the prototype into its own shape; `Object.create` makes objects with
  their prototype directly.
- **Why:** freeze, seal and `defineProperty` on indices are common;
  per-entry attributes need no new cell kind and no change to the dense
  fast paths. Prototype changes are rare, and dictionary shapes are
  already per object.
- **Rejected:** an attribute byte per dense slot (cost on every dense
  read and write for a rare case); store-wide sealed/frozen flags on
  dense stores (a second representation to keep in step; may come back
  if frozen arrays turn out to be hot, since sparse lookup is linear,
  D-040); a shape transition per prototype change (shape trees keyed by
  prototype would grow without bound).

## D-072 Benchmark baseline for a populated Object.prototype; fuzz heap of 16 chunks
- **Status:** Accepted (autopilot, 2026-12-22). Task 1.13a.
- **Choice:** baseline rewritten. Adding a named property now scans
  `Object.prototype`'s seven properties for an inherited setter or
  read-only property, where it was empty: `scaling/many_props_*`
  +4.7–5.1%. `scaling/index_grow_*` +3.1% (the extensibility check reads
  the shape once more, then the hint load). `interp/properties` −1.7%,
  the rest within 0.8%. Every real script has these properties, so this
  is the honest cost (as in D-064). The `run_script` fuzz target's heap
  goes from 8 to 16 chunks (4 MiB): the new intrinsics take three more
  size-class chunks, and engine setup no longer fit in 2 MiB.
- **Rejected:** a key table for `Object.prototype`'s shape below
  `TABLE_MIN` (D-064 found hashed lookups slower than short scans);
  leaving `Object.prototype` empty until a cache exists.

## D-080 Array literals, spread and rest: build an array, then call with it
- **Status:** Accepted (autopilot, 2026-12-22)
- **Context:** task 1.12b. Register calls take a contiguous range whose
  length is fixed when compiling; a spread's length isn't known then.
- **Decision:** an argument list with a spread element is evaluated into
  a new array held by a compiler temporary (`NewArray`, `ArrayPush`,
  `ArraySpread`, the ops array literals use, plus `ArrayElide` for
  holes), then `CallSpread`, `TailCallSpread` or `ConstructSpread` passes
  its elements. `CallSite::spread` tells the dispatch loop; ordinary
  calls keep their registers and pay one branch. No script code can see
  the array, so its elements stay rooted during the call set-up. More
  elements than the frame stack has slots is a `RangeError` before
  anything is copied. A rest parameter is an ordinary local filled by
  `CreateRest` from the frame's extra arguments, after every default
  value; it counts in neither `params` nor `length`.
- **Array.prototype** exists from here on (an array inheriting from
  `Object.prototype`), so literals have the right prototype; reading a
  method it doesn't have yet fails cleanly, as for the other prototypes.
  `length` is found on an array anywhere on the prototype chain.
- **Iteration:** without symbols no script can define or replace
  `Symbol.iterator`, so spread handles arrays by index and strings by code
  point, and everything else is a `TypeError`. 1.12c must generalize
  `Interp::array_spread` when `Symbol.iterator` exists (1.13c).
- The toy context refuses all of these cleanly; Node is the reference.
- **Rejected:** pushing spread values straight onto the frame stack
  (later arguments can run calls that need the space above the frame); a
  separate argument-list cell kind (an array does the job).

## D-125 Array built-ins skip absent indices; species without symbols; bench baseline
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13f (held for
  John's merge, branch `hold/1.13f`, which also carries hold/1.12b and
  hold/1.13a merged in).
- **Choice:** `Array.prototype`'s methods are generic (\[\[Get\]\], Set,
  HasProperty, DeletePropertyOrThrow on any object), in
  `builtins/array.rs`. A loop whose every touched index is an element key
  (below 2^32 − 1) and that writes only to `O` or a fresh array runs no
  script code (elements are data properties, objects are ordinary), so it
  visits only the steps that touch an index present on `O`'s chain when it
  starts; `join` skips runs of holes the same way, finding the present
  indices again only after an element's `toString` ran. Dense arrays whose
  prototypes hold no elements move elements inside their store for
  `shift`, `unshift` and `splice` (`elements::move_dense`); `push` appends
  in place; `elements::set` appends at an array's end without the general
  path; shrinking a dense array no longer copies its elements. Without
  symbols, `Get(C, @@species)` is `C` when `%Array%` is on `C`'s
  prototype chain and `undefined` otherwise; `IsConcatSpreadable` is
  IsArray. `Interp::construct_value` makes `Construct` available to
  built-ins. Script assignment to an array's `length` goes through
  ArraySetLength.
- **Benchmarks:** baseline rewritten. `interp/global_strings` +4.2%:
  measured with and without the 15 new `Array.prototype` functions (4.53M
  without, 4.74M with); more live built-in objects make the run's
  collections cost more, the same honest cost as D-064 and D-072.
  `interp/arrays` +3.75%: measured on the merge of hold/1.12b and
  hold/1.13a before any 1.13f code, so it comes from combining those two
  (1.13a's extra element checks on 1.12b's array creation); the combining
  run should look at it. `scaling/array_grow_*` −15% and `spread_*` −9%
  from the append fast path. New pair `scaling/push_pop_*`.
- **Left:** sparse stores have linear lookup, so `shift`/`unshift`/`splice`
  on large sparse arrays are slow; array-likes with indices at or past
  2^32 − 1 take every step; an over-long `join` result fails cleanly
  instead of a RangeError (as `make_string` does); ToNumber of objects
  and strings in `length` assignment fails cleanly until 1.13d. The
  "no prototype elements" check in `move_in_store` must also require
  ordinary prototypes once String wrappers, proxies or typed arrays exist.
- **Rejected:** spec-literal loops over every index (an array with one
  element at 10^6 made `shift` a million steps); a separate fast path per
  method on dense arrays only (two copies of every algorithm).

## D-090 `call` and `apply` are applied in the call path, not run as built-ins
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13b (branch
  `hold/1.13b`, held for John's merge go-ahead).
- **Context:** built-ins run to completion without a frame (D-064), so a
  built-in can't call a script function. `Function.prototype.call` and
  `apply` exist only to call one.
- **Decision:** when the callee of a call (or of a getter or setter call)
  isn't a closure, the interpreter first hands callee, `this` and
  arguments to `builtins::unwrap_call`, which applies
  `Function.prototype.call` (§20.2.3.3), `apply` (§20.2.3.1, with
  CreateListFromArrayLike) and bound functions (§10.4.1.1) in a loop until
  it reaches a closure, which gets an ordinary frame (a tail call stays a
  tail call: PrepareForTailCall is the hop replacing the call), or
  anything else, which goes to the host call path as before (a host
  function, another built-in, or a `TypeError` for a non-callable).
  The closure fast path is unchanged. Limits per call, each a
  `RangeError` like a call stack overflowing: 2^16 hops (a cycle such as
  `apply.apply(apply, a)` with `a[1] = a`, a chain of more than 2^16
  bound functions, or 2^16 nested `call`s), 2^16 arguments from `apply`
  or a bound function, and 2^20 argument values copied in all. Every hop,
  and every 4,096 elements read by CreateListFromArrayLike, polls the
  interrupt flag, so the watchdog can stop long unwrapping (review of
  1.13b). Calling `call` or `apply`
  through any other route (none exists) fails cleanly.
- **Why:** one frame per call, like `f(x)`; no re-entrant interpreter
  loop (which would need a second dispatch loop on the Rust stack, and
  breaks tail calls and the frame-stack-only design of ARCHITECTURE.md
  §3); the hot closure path pays nothing.
- **Rejected:** a re-entrant `Interp::call_function` that runs a nested
  dispatch loop (built-ins will need it eventually for callbacks, 1.13g,
  but it is a bigger change and its own decision); new bytecode ops for
  `call`/`apply` (the compiler can't know what `f.call` is).

## D-091 Bound functions are host functions with a `BOUND` flag and an environment cell
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13b.
- **Decision:** a bound function exotic object (§10.4.1.3) is a function
  object (D-057) with the `HOST` flag and the new object header flag
  `object::BOUND` (bit 12). Its internal word's high half is an
  environment cell (no parent) holding \[\[BoundTargetFunction\]\],
  \[\[BoundThis\]\] and \[\[BoundArguments\]\] in its slots, in that order;
  the low half is 0. The object tracer reports the high half for `BOUND`
  objects as it does for closures. Host-function and built-in lookups
  exclude `BOUND`. Its prototype is the target's \[\[GetPrototypeOf\]\];
  it has `length` and `name` (`bound <name>`) like other functions and no
  `prototype`.
- **Why:** reuses the function layout, the existing traced edge in the
  internal word and an existing cell kind (an environment cell is already
  a traced array of values), so the tracer, heap verifier and every
  object operation work unchanged; no new cell kind. Not a heap or GC
  design change (D-062): an object flag and one more traced edge of an
  existing shape, like ropes (D-067).
- **Rejected:** a new cell kind for bound data (tracer, verifier and
  `CellKind` changes for the same effect); hidden properties on the
  function (visible to property enumeration later, and keys would need
  reserving); flattening bound-of-bound chains at creation (allowed only
  when unobservable; not needed for correctness, revisit if a benchmark
  shows deep chains).
- **Known gaps:** a target whose prototype is `null` can't exist yet
  (`Object.setPrototypeOf` is 1.13a); `bind` on such a target fails
  cleanly until `new_function_object` accepts a null prototype.

## D-092 `new` and `instanceof` through bound functions follow the target chain
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13b.
- **Decision:** `Construct` unwraps a chain of bound functions first
  (§10.4.1.2): bound arguments are prepended at each level and, because
  `new` passes the callee as newTarget, newTarget becomes each target in
  turn, so the final target is both the constructor and `new.target`.
  Whether the result is a constructor is decided on that final target
  (a bound function has \[\[Construct\]\] exactly when its target does),
  so `new (arrow.bind())` is a `TypeError`. `instanceof` with a bound
  function on the right uses the end of the bound chain (OrdinaryHasInstance
  step 2; without `Symbol.hasInstance` the recursive InstanceofOperator is
  OrdinaryHasInstance again).
- **Rejected:** a separate newTarget operand through the construct path
  (nothing can make newTarget differ from the final target until
  `Reflect.construct` and `super` exist; they will add it).

## D-093 Minimal `Function.prototype.toString`: NativeFunction syntax for every function
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13b.
- **Decision:** `toString` returns `function <name>() { [native code] }`
  for every callable `this` and throws a `TypeError` otherwise. The name
  is a built-in's initial `name`, or a script function's own string
  `name`; it is left out when it isn't an ASCII IdentifierName (bound
  functions, accessors, `Function.prototype`, embedder host functions).
  OrdinaryToPrimitive in built-ins recognises it, so `String(f)` works.
- **Known gap:** §20.2.3.5 step 2 requires a script function's source
  text; the compiler keeps no source spans yet. A later task stores each
  function's source range in its template and returns the slice.
  Test262's `assertToStringOrNativeFunction` accepts NativeFunction text,
  so `Function/prototype/toString` tests on script functions count as
  passes before source text exists; that task re-checks them.
- **Rejected:** a made-up body for script functions (no grammar allows
  it and it would mislead); leaving `toString` out (Test262's harness
  and real code call it on built-ins).

## D-094 CreateListFromArrayLike and ToLength in built-ins
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13b.
- **Decision:** `apply`'s CreateListFromArrayLike (§7.3.18) reads
  `length` along the prototype chain, with an array's exotic `length`
  found where it sits, and applies ToLength (§7.1.20; ToNumber for
  primitives including strings, a clean failure for objects until
  ToPrimitive, 1.13d). Indices come from the elements store, which holds
  only data properties, so no script code can run and nothing
  allocates while the list is built. A `length` getter fails cleanly.
- **Why:** these are the shared helpers later array-like built-ins
  (1.13f/g) need; they live in `builtins/function.rs` until a second user
  moves them to `builtins/mod.rs`.

## D-081 Callback methods: skip absent indices fresh before each step; combining 1.13a with 1.13b
- **Status:** Accepted (autopilot, 2026-12-23)
- **Context:** task 1.13g (lane B, held for John's merge). The spec's
  loops test HasProperty for every index below `length` (up to
  2^53 − 1). Callbacks can add or delete elements. This branch also
  merges 1.13f (built on 1.13a, where built-ins call script code, D-070)
  with 1.13b (which applies `call`, `apply` and bound functions in the
  call path and assumed built-ins never run script code, D-090).
- **Decision (skipping):** before each step, `next_present` (and
  `prev_present` for `reduceRight`) computes the next index that some
  object on the prototype chain has *now*: element stores through
  `elements::next_index` / `prev_index`, and canonical numeric named
  keys (2^32 − 1 and up) for array-likes. HasProperty runs no script
  code while there are no proxies, so this is what stepping one index
  at a time would find. Unlike 1.13f's snapshot (`Present`, D-125) it
  is recomputed after every Get and callback, so it stays correct with
  getters and with accessor elements once they exist. Proxies (Phase 2)
  must turn it off. The `find` family calls the predicate for every
  index, as the spec says.
- **Cost:** a dense array costs O(1) per step. A sparse store costs
  O(entries) per step, the same order as its linear lookup (D-040). The
  named-key scan runs only for lengths past 2^32 − 1.
- **Decision (roots):** a step's temporaries are dropped at its end
  (`temps_mark` / `pop_temps`), so long loops don't fill the frame
  stack; the accumulator is re-kept after each call. After unwrapping
  changed the callee, `call_host_kept` keeps the callee, `this` and the
  arguments in temporaries while a built-in or host function runs (in
  the interpreter's `call_other` and in `call_value`). Unwrapped values
  may live only in an `apply` list or a bound function that script code
  can drop. Plain calls skip `unwrap_call` through a one-read fast path
  (it cost about 7% on `push_pop`).
- **Merge:** `call_value`, `construct_value` and `is_constructor` go
  through bound functions, `call` and `apply`. A spread call checks
  callable or constructor before it collects its arguments. 1.13b's
  `function.rs` Get still refuses getters (`bind`'s `name`/`length`,
  `apply`'s `length`). Lifting that is follow-up work: it is now safe,
  but it wasn't part of this task.
- **Rejected:** a step per index (too slow for sparse arrays and huge
  array-likes); 1.13f's snapshot (callbacks change the array); keeping
  every built-in's arguments on every call (a push per argument on
  every built-in call, needed only after unwrapping).

## D-082 `Array.prototype.sort`: stable merge sort over a private holder array
- **Status:** Accepted (autopilot, 2026-12-23)
- **Context:** task 1.13g. The sort must be stable, and SortCompare can
  run script code and throw at any comparison.
- **Decision:** SortIndexedProperties collects the present values (with
  D-081's skipping) into a private array that no script can reach. That
  array keeps the values alive while a Rust vector of the same values is
  sorted with a fallible bottom-up merge sort: insertion sort for runs
  of 8, and an already ordered pair of runs is not merged, so sorted
  input is linear. With no comparator, when every value is a primitive,
  each value's ToString is computed once. With objects present, ToString
  runs at every comparison, as SortCompare says. The values are written
  back with Set, then the own indices from itemCount to len are deleted.
  Only the own indices present are visited: deleting an absent property
  does nothing.
- **Rejected:** `slice::sort_by` (it can't stop at a thrown comparison,
  and it may panic on an inconsistent comparator); keeping each value
  as its own temporary (that limits a sort to the frame stack's size).
## D-073 Symbols: their own cells, keyed by identity in shapes
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13c (lane A,
  held for John's merge). Inside D-001 (symbols already had their
  `OtherKind` tag) and D-060 (keys hashed by offset).
- **Choice:** a symbol is a `Symbol` cell (kind 13: header, description
  value), valued `Value::other(Symbol, cell)`. Symbols are property keys
  by identity: their cell goes where an atom goes in shapes, key tables
  and dictionaries, which compare and hash by offset; the object model's
  key parameters stay typed `JsString`, a symbol cell is cast to it
  (`symbol::key_cell`) and listings tell them apart by the kind byte.
  `RootedValue::Symbol` roots one. `Symbol.for`'s registry is in
  `Tables` (strong, with a set of offsets for `keyFor`). Built-ins: the
  `Symbol` constructor, `for`, `keyFor`, the 13 well-known symbols,
  `Symbol.prototype` (`toString`, `valueOf`, `description`,
  `@@toPrimitive`, `@@toStringTag`), `Object.getOwnPropertySymbols`,
  `@@toStringTag` in `Object.prototype.toString`, `@@toPrimitive` in
  the built-ins' ToPrimitive, `String(symbol)`. The interpreter gets
  symbol keys (`o[sym]`, literals, accessors, `in`, `delete`), symbol
  bases for reads (`sym.description`, Symbol.prototype with the symbol
  as receiver), and TypeErrors for a symbol in `+` and templates.
  `instanceof` fails cleanly when a `@@hasInstance` would be called.
  Members still to come (`Function.prototype[@@hasInstance]`,
  `Array.prototype[@@iterator]`, `[@@unscopables]`) fail cleanly on
  read, write, define, delete and reflection.
- **Why:** reusing the offset-keyed shape machinery needs no new key
  representation; a cast at one boundary is cheaper than making every
  object-model function generic.
- **Rejected:** symbols as specially flagged string cells (a string
  API would accept them silently); a separate symbol-keyed property
  table per object (a second lookup on every miss).
- **Known gaps:** wrapper objects (`Object(sym)`), the interpreter's
  own ToPrimitive, ToNumber and loose equality of symbols, writes and
  deletes on symbol bases (1.13d); host functions see a symbol as an
  object; computed-key function names are `""` (as for string keys).
  Shape transitions are strong (Phase 1), so a fresh symbol used as a
  key on fresh objects is never collected and lengthens the root
  shape's sibling scan, as distinct computed string keys already do;
  weak transitions (Phase 5) fix both.
- **Review:** three Critic rounds, all findings fixed (symbol keys
  rooted across script calls, unfinished well-known-symbol members on
  every path, user `@@toPrimitive` / `@@hasInstance`, toStringTag up
  the chain); the round-3 fixes had no fourth review.

## D-074 Primitive wrappers with a trailing value word; operators convert through the built-ins
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13d (lane A,
  held for John's merge).
- **Choice:** a Boolean, Number, String or Symbol object is an ordinary
  object with header flag `WRAPPER` (bit 12) and its primitive in a
  trailing word after the inline slots, like a function's internal word
  (D-057), traced as a value. ToObject makes them (prototypes
  `Boolean.prototype`, `Number.prototype`, `String.prototype`,
  `Symbol.prototype`). A String object's indices live in a dense
  elements store flagged `DENSE_FROZEN` (every element enumerable,
  neither writable nor configurable; Latin-1 characters as shared
  atoms), plus a non-writable `length`; a different element turns the
  store sparse first. The interpreter's operators convert objects and
  symbols through the built-ins (`interp/coerce.rs`: ToPrimitive with
  `@@toPrimitive`, ToNumber, ToString, ToPropertyKey, IsLooselyEqual,
  IsLessThan, in the spec's order), behind a kind check that keeps the
  number and string fast paths as they were. Primitive bases read
  their prototype (`(5).toFixed(2)`) and call inherited setters with
  the primitive as `this`. Sloppy `this` is boxed once per call (the
  frame's `this` slot is overwritten, closing D-059's gap). Sloppy
  writes to a non-writable global are ignored (strict: TypeError), and
  function declarations get `GlobalKind::Function` for
  CanDeclareGlobalFunction and CreateGlobalFunctionBinding. New globals:
  `Boolean`, `Number`, `parseInt`, `parseFloat`, `isNaN`, `isFinite`,
  `globalThis`, `NaN`, `Infinity`, `undefined`.
- **Why:** one trailing word reuses the function-object layout and the
  tracer; a frozen dense store keeps String objects' index reads O(1).
- **Rejected:** wrapper data as a hidden property (visible to
  reflection); a lazy String exotic \[\[GetOwnProperty\]\] (every
  reflection path would need it; may come later for the cost below);
  making every built-in conversion a separate interpreter op.
- **Known gaps:** boxing a string copies all its indices (O(n) per
  sloppy method call on a long string); a String object with an extra
  index turns sparse (linear lookup, D-040); GlobalDeclarationInstantiation
  still creates bindings one by one, so a failing check can leave earlier
  ones; CanDeclareGlobal* ignore a non-extensible global object;
  `parseInt` is approximate for radixes that aren't powers of two (as
  the spec allows).
- **Review:** three Critic rounds; all serious findings fixed (setters on
  primitive prototypes, string indices past the length, global function
  declarations, exact power-of-two `parseInt`, String object storage
  and size limit, store rewrites on no-op defines and freeze); the
  round-3 fixes had no fourth review.

## D-075 Number formatting from the exact decimal expansion, rounded half up
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13d.
- **Choice:** `toFixed`, `toExponential` and `toPrecision` take the
  double's exact decimal digits from Rust's formatter and round half up
  themselves (the spec's "pick the larger n"); only as many digits as
  needed are formatted (`digits_for`: a shorter format can only change
  the digits used through a carried run of 9s, which leaves too few
  digits and falls back to the full 800-digit expansion). `toString`
  with a radix other than 10 gives the exact integer part and fraction
  digits until they tell the value from its neighbours (half an ulp),
  rounding the last digit. `toExponential()` without digits uses the
  shortest round-trip digits.
- **Why:** correct by construction, no big-number code; the Critic
  matched it against Node on about 330,000 outputs.
- **Rejected:** Rust's own rounding (half to even); a hand-written
  bignum Steele-White/Grisu (more code for the same results).

## D-076 String methods on code units, read in place for string receivers
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13e (lane A,
  held for John's merge).
- **Choice:** `String.fromCharCode`, `String.fromCodePoint` and the
  `String.prototype` methods that need no RegExp (`at`, `charAt`,
  `charCodeAt`, `codePointAt`, `concat`, `endsWith`, `includes`,
  `indexOf`, `isWellFormed`, `lastIndexOf`, `padEnd`, `padStart`,
  `repeat`, `slice`, `split` with string separators and object
  separators' `@@split`, `startsWith`, `substr`, `substring`, the case
  mappings, `toWellFormed`, `trim*`, with `trimLeft`/`trimRight` the same
  functions as `trimStart`/`trimEnd`) work on UTF-16 code units
  (`builtins/string_methods.rs`). For a string receiver the index and
  position methods convert their arguments first (ToString of a string
  can't be observed), flatten a rope once and read the cell in place
  (bulk copies for long ranges, a short in-place window before a long
  search). Searches are linear (Knuth-Morris-Pratt past four units).
  Case mapping is Rust's full Unicode mapping per code point (lone
  surrogates kept); Final_Sigma uses a Case_Ignorable range table from
  the UCD (version 16.0, Unicode License v3) and Cased derived from the
  standard library. Too-long results are RangeErrors. U+0085 is no
  longer JS whitespace (it is Cc, not Zs; StringToNumber and trim).
- **Why:** code units are what the spec defines; reading in place keeps
  per-character loops linear.
- **Rejected:** a Unicode-properties dependency (one table is enough);
  building the methods on Rust `String` (loses lone surrogates).
- **Known gaps:** RegExp methods, `normalize`, `localeCompare`, the HTML
  methods, `String.raw` and `@@iterator` fail cleanly; Case_Ignorable is
  Unicode 16 while the mappings follow the standard library's version
  (17 now, about 45 code points); methods other than the in-place ones
  copy the receiver once per call; `toLocale*Case` ignore locales.
- **Review:** three Critic rounds; all findings fixed (Final_Sigma and
  quadratic scans, receiver copies, rope reads, NEL, bulk reads); the
  round-3 fixes had no fourth review.

## D-127 JSON: own parser building values directly; shared depth limit; bench baseline after combining lanes
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13i (held for
  John's merge, branch `hold/1.13i`, which merges hold/1.13e into
  hold/1.13g because 1.13i needs both 1.13e and 1.13f).
- **Choice:** `JSON.parse` has its own parser over the code units of
  ToString(text) (`builtins/json.rs`), not the compiler's: JSON is a
  small strict grammar, and building values as it parses avoids an AST.
  Nesting uses an explicit stack (no recursion); each open container is a
  temporary until stored in its parent. Objects are filled with
  CreateDataProperty in source order (a repeated key keeps its first
  position, its last value; `__proto__` is an own property). Keys are
  atoms like every named key (D-070). `JSON.stringify` appends to one
  code-unit buffer, cutting off a member whose value is undefined; a
  string's quoted length is measured before it is copied, and the output
  past `MAX_STRING_UNITS` is a RangeError.
- **Depth:** the reviver walk and SerializeJSONProperty recurse in Rust.
  Their levels are counted in `Interp::json_depth`, shared by nested
  `JSON` calls from `toJSON` or a reviver, and past 2000 levels in all
  are a RangeError (engines throw one when their stack runs out). A
  per-call limit let nested calls overflow the native stack (review).
- **Merge:** BOUND (1.13b) and WRAPPER (1.13d) both took object header
  bit 12; WRAPPER is now bit 13. `basics/strings.js` stays pending on
  `replaceAll` (it never matched: 1.13e had no spread to run it).
- **Benchmarks:** baseline rewritten. `interp/global_strings` +6.0%
  (4.54M → 4.82M): measured on the merge commit before any JSON code at
  4.81M, so it comes from combining the two lanes' built-ins (more live
  built-in objects make the run's collections cost more, as D-064, D-072
  and D-125 found); JSON itself adds 0.05%. The combining run should
  expect the same.
- **Left:** atoms are never freed, so parsing many distinct keys grows
  memory for the engine's life; many distinct one-key object shapes are
  slow (shape layer, not JSON); `json-parse-with-source` (rawJSON,
  reviver context) is not implemented; `Function.prototype.toString`
  shows an empty name for the 1.13c/d/e built-ins (`Builtin::name` knows
  only some tables), for the combining run.
- **Rejected:** parsing JSON with the compiler's parser and evaluating
  (an AST for data, and JSON differs from ECMAScript in details); a
  recursive descent parser (native stack on deep input); building the
  parts of each object as strings and joining them (one buffer is
  linear).
## D-120 `Math` as one built-in variant; `Math.random` through the host
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13h, lane H (held
  on branch `hold/1.13h`, not merged).
- **Choice:** `Math` (ECMA-262 §21.3) lives in
  `crates/ferrojs-vm/src/builtins/math.rs`: an ordinary object
  (prototype `Object.prototype`) with the eight constants (not
  writable, enumerable or configurable) and 36 functions (writable,
  configurable, not enumerable), installed as global `Math` (writable,
  configurable). The functions are one `Builtin::Math(MathFn)` variant,
  stored in the internal word at index `0x100 + MathFn` (`MATH_BASE`,
  with a compile-time check that the other built-ins stay below it), so
  `Builtin`'s main list doesn't grow by 36 entries and later namespaces
  can take their own range the same way. The interpreter gets a `host`
  field (the `Vm`'s `Box<dyn Host>`, D-041) and `Math.random` returns
  `host.random()`. Transcendental functions use Rust's `f64` methods
  (the spec allows implementation-approximated results), with explicit
  special values where the spec fixes them (`acosh(1)` is +0, `atanh(±1)`
  is ±∞, ...). `Math.round` uses `n - floor(n) >= 0.5`, which is exact;
  `Math.f16round` rounds once from binary64 (ties to even) instead of
  through binary32, so it has no double-rounding error; `max`, `min` and
  `hypot` coerce every argument before looking at any, on the Rust stack
  for up to 8 arguments.
- **Rejected:** a `libm` dependency for bit-identical results on every
  platform (not needed by the spec or Test262; the diff corpus prints
  only results every libm gets right); 36 new entries in `Builtin` (a long
  list in a shared file for one namespace); keeping a generator in the
  engine (D-041 puts randomness in the host).
- **Left:** `Math[@@toStringTag]` (symbols, 1.13c); ToNumber of objects
  (ToPrimitive, 1.13d: an object argument fails cleanly, throwing
  `undefined`); `Math.sumPrecise` (ES2026, iterates its argument: needs
  iterators); BigInt and Symbol arguments need a TypeError branch in
  `math::to_number` once those values exist.

## D-121 Built-in objects get all their slots inline; fuzz heap 16 chunks
- **Status:** Accepted (autopilot, 2026-12-23). Task 1.13h.
- **Choice:** the heap gives each small-cell size class its own chunk
  (D-022), so engine setup uses about one 256 KiB chunk per size class
  it touches. Adding 44 properties one by one grew `Math`'s out-of-line
  storage through several size classes: setup needed 9 chunks instead of
  6, and the `run_script` fuzz target (8 chunks) failed to start. `Math`
  is now made with one inline slot per property (one cell; setup needs 8
  chunks), and the fuzz target's heap is 16 chunks (4 MiB), since every
  built-in task adds size classes. Later built-in objects should be made
  the same way (inline slots for their known properties).
- **Rejected:** keeping 8 chunks (setup would fill it exactly, and the
  next built-in would break the fuzz run); shrinking the size-class
  scheme (a GC design change, D-062).
## D-110 Internal slots on objects
- **Status:** Accepted (autopilot, 2026-12-22, task 1.14; branch
  `hold/1.14`, held until John lifts the merge hold)
- **Choice:** header flag `INTERNALS` (bit 12) marks an object whose
  cell has, after the inline slots and a function's internal word, one
  word (tag, slot count) and that many value slots, traced by the
  `Tracer`. Tags are engine-wide (`object::tag`). Promises keep
  [[PromiseState]], [[PromiseResult]], the reaction lists and
  [[PromiseIsHandled]] there; reactions, job records and the state of
  anonymous built-in functions (resolving functions, the capability
  executor, `finally`'s helpers) are internal objects with prototype
  `null` that script code never sees. Later built-ins with internal
  slots (Map, typed arrays, generators) can use the same layout.
- **Rejected:** a new cell kind per record (a tracer branch and kind
  byte for each); hidden properties (no symbols yet, and they would
  show through reflection); storing state in spare inline slots (the
  shape can claim them for user properties).

## D-111 Built-ins call script code by nesting the interpreter
- **Status:** Accepted (autopilot, 2026-12-22, task 1.14)
- **Choice:** `Interp::call_value` / `construct_value` run a closure in
  a new entry frame (no caller) above everything on the frame stack,
  with a nested dispatch loop (`run_loop`); built-ins and host functions
  run directly. A throw comes back as `Err` with the exception pending;
  `take_exception` lets a built-in catch it but never catches
  termination or out-of-memory. Built-ins keep values across calls and
  allocations in frame-stack temporaries (`push_temp` / `pop_temps`),
  which the collector traces; `call_value` keeps the callee and the
  arguments there for the call. Every call from a built-in, whatever
  the callee (a built-in calling a built-in recurses on the Rust stack
  too), counts toward a nesting limit of 300 (`MAX_NATIVE_DEPTH`, a
  RangeError beyond): the heaviest path found needs about 1.3 MiB of
  Rust stack at the limit in a debug build (under a 2 MiB test thread)
  and well under 512 KiB in release. Embedders should run the engine on
  a thread with at least 1 MiB of stack.
- **Rejected:** continuation-passing built-ins that return to the
  dispatch loop (every spec algorithm that calls user code would have
  to be split into resumable states; needed later for generators, not
  for promises); a separate handle-stack scope per built-in (the
  interpreter owns the scope, so nested scopes can't call back in).

## D-112 Jobs are engine records, ordered by the host
- **Status:** Accepted (autopilot, 2026-12-22, task 1.14)
- **Choice:** a queued job is an internal object (PromiseReactionJob or
  PromiseResolveThenableJob) kept in `Tables::jobs` under a fresh id
  (a `Global` root) and the id goes to `Host::enqueue_job` (D-041);
  `Vm::run_jobs` asks `Host::next_job` until it returns `None`, running
  each in its own root scope. `Vm::run_script` doesn't run jobs; the
  embedding API's `Engine::run` runs the script, then the jobs (also
  after a script that threw, but not after termination or
  out-of-memory), reporting the first error and draining the rest of
  the queue after a job's uncaught exception. Jobs still queued after
  termination or out-of-memory run on the next `run_jobs` (the host
  contract in `host.rs`).
- **Rejected:** a queue inside the engine that ignores the host hook
  (D-008 makes job order the embedder's); the host owning job records
  (they hold heap references, D-041).

## D-113 SpeciesConstructor without symbols
- **Status:** Accepted (autopilot, 2026-12-22, task 1.14)
- **Choice:** until symbols exist (1.13c) the only @@species property
  would be `%Promise%`'s getter, which returns its `this`. So
  SpeciesConstructor(O, %Promise%) takes C = O.constructor as the
  species exactly when C is `%Promise%` or has it on its prototype
  chain, otherwise the default; observably identical to the spec while
  no script can make a symbol-keyed property. When 1.13c lands, the
  `Promise[@@species]` getter is added and the emulation is replaced by
  Get(C, @@species). `Promise.prototype[@@toStringTag]` waits for the
  same task.
- **Rejected:** ignoring O.constructor (wrong for subclass-like
  constructors and for the TypeError on a non-object constructor).

## D-114 No rejection tracking yet
- **Status:** Accepted (autopilot, 2026-12-22, task 1.14)
- **Choice:** HostPromiseRejectionTracker does nothing: an unhandled
  rejection is silent (Node prints it and exits with an error, so the
  differential corpus avoids them). A `Host` hook for it comes with the
  embedding work that needs it. Related gap: `Invoke` on a primitive
  `this` (in `catch`/`finally`) finds no method, since primitive
  prototypes don't exist yet; it becomes GetV with 1.13d.
- **Rejected:** printing unhandled rejections from the engine (that is
  the host's policy, D-008).
## D-105 Classes: a class environment holds home objects, the inner name and field keys
- **Status:** Accepted (autopilot, 2026-12-22). Task 1.12e (lane E,
  branch `hold/1.12e`, not merged: merge hold).
- **Choice:** every class evaluation pushes an environment for the class
  scope. After the scope's captured bindings it has synthetic slots: the
  two home objects (prototype, constructor), the instance field
  initializer, a declaration's inner name binding, and one slot per
  computed field key. `super`, the class's own name inside its body and
  field keys are environment reads, so function objects keep the D-057
  layout (no \[\[HomeObject\]\] word). Class constructors are closures whose
  template has a `ClassKind` (none, base, derived); `call()` and
  `call_accessor()` refuse them with a `TypeError`. New ops (at the end of
  the list): `CreateClass`, `DefineMethod` (methods, getters, setters and
  fields, non-enumerable except fields, optional SetFunctionName from a
  computed key), `GetPrototypeOf`, `GetSuper`, `SetSuper`,
  `SuperConstruct`, `SuperConstructForward`, `BindThis`. Runtime code is in
  `interp/class.rs`, compiler code in `codegen/class.rs`.
- **Why:** no change to the function object layout or the heap; the
  compiler already reaches outer bindings through environments.
- **Rejected:** a second internal word for \[\[HomeObject\]\] and
  \[\[Fields\]\] (every function gets bigger, and layout changes ripple into
  the call path); hidden properties (visible to reflection later).

## D-106 `super()` is a construct with the running `new.target`
- **Status:** Accepted (autopilot, 2026-12-22). Task 1.12e.
- **Choice:** `super(args)` compiles to `LoadClosure`, `GetPrototypeOf`
  (GetSuperConstructor, before the arguments), the arguments,
  `SuperConstruct` (a `Construct` whose `new.target` is the frame's;
  IsConstructor checked there), `BindThis`, then a call of the field
  initializer. A derived default constructor uses `SuperConstructForward`,
  which passes the frame's own arguments without iterating them.
  OrdinaryCreateFromConstructor reads `new.target`'s `prototype`.
- **Rejected:** spread-based default constructors (spread is 1.12b, and the
  spec no longer iterates there).

## D-107 Derived constructors: `this` starts as the TDZ marker; the result is checked on return
- **Status:** Accepted (autopilot, 2026-12-22). Task 1.12e.
- **Choice:** a derived constructor's frame starts with the TDZ marker in
  its `this` slot (`this_value()` maps an undecodable slot to the marker);
  `this` reads add `CheckInitialized`. On a return to a construct
  (`CONSTRUCT` flag) of a non-object from a derived constructor, the
  dispatch loop applies \[\[Construct\]\] steps 10–14; a throw there pops
  the frame first and unwinds from the call site, so the constructor's
  own handlers don't catch it. Derived constructors make no tail calls.
- **Rejected:** checking in compiled code at every `return` (wrong with
  `finally`, and the throw would be catchable inside the constructor).

## D-108 Fields and static blocks are synthetic methods
- **Status:** Accepted (autopilot, 2026-12-22). Task 1.12e.
- **Choice:** one synthetic function defines every instance field on
  `this` (DefineField, in order); a base constructor calls it at entry
  (before parameter defaults), a derived one after `super()`. Each static
  field and static block is a function called once with `this` = the
  class, after the class binding is initialized. Field functions have no
  semantic scope: they are compiled with the class scope as a "virtual"
  scope, and every reference in a field initializer counts as captured.
  `ClassStaticBlock` scopes are function boundaries for the analysis.
  Computed field keys go through ToString at definition time.
- **Rejected:** inlining field initializers into each constructor (the
  default and explicit constructors would each carry a copy, and the
  references would need two compilations).

## D-109 NamedEvaluation for declarations; what classes leave unsupported
- **Status:** Accepted (autopilot, 2026-12-22). Task 1.12e.
- **Choice:** `var/let/const x = <anonymous function, arrow or class>`
  names the value `x` (anonymous classes in object literals and fields
  too). Refused cleanly: private names, auto-accessors, decorators,
  generator/async methods, spread in `super(...)`, `super` in arrows and
  object-literal methods, `super.x++`, `delete super.x`, methods and
  accessors under array-index keys (the elements store has no attributes
  or accessors, D-040), object computed keys (ToPrimitive, 1.13).
- **Known gaps (review):** SetFunctionName from a computed field key runs
  after an anonymous class value is made, so it overwrites a static
  `name` member; `super[k] = v` reads the super base after `v` and
  compound forms run ToPropertyKey twice (unobservable until object keys
  and `setPrototypeOf` exist); each field define re-interns its key.
## D-115 QuickJS comparison: wall-clock scripts, checked outputs, not a gate step
- **Status:** Accepted (autopilot, 2026-12-22; lane G, held branch `hold/1.15`)
- **Context:** task 1.15 asks for the interpreter-vs-QuickJS ratio
  (Phase 1 target: within 2×, PLAN.md). FerroJS on `main` has no array
  literals, `Math`, `for-in` or `String.prototype` methods yet, so no
  published suite (SunSpider, Octane, JetStream) runs.
- **Decision:** eleven small scripts in `crates/ferrojs-bench/scripts/`
  written in the subset `main` supports (calls, closures, constructors
  and prototypes, named and integer-keyed properties, strings, bit
  operations, exceptions, allocation-heavy trees, float math with a
  hand-written square root, and a `startup` script). Each prints one
  checksum and declares `// expect:` (full size) and `// small:` (a
  `BENCH_SIZE` and its output), both computed with Node.js. The `vsqjs`
  tool (`tools/vs-quickjs.sh`) runs each script once per engine to check
  the output, then N times alternating, and reports the median wall time
  per engine, the ratio, and the geometric mean ratio over all scripts
  but `startup` (reported separately: it is process start, not
  interpreter speed). A unit test runs every script at its small size
  through the embedding API, so scripts can't silently break on FerroJS.
  The reference is current QuickJS built from
  `github.com/bellard/quickjs` (`make qjs`); Ubuntu's `quickjs` package
  (2021-03-27) is the fallback and is reported alongside when used.
- **Not a gate step:** wall time varies with the machine and its load
  (the `trees` script moved 9.6 s → 12.3 s between two runs here); the
  gate stays on deterministic instruction counts (D-015). The ratio is
  re-measured by hand or by a weekly run and recorded in
  `docs/reports/quickjs.md`.
- **Rejected:** instruction counts for QuickJS under Valgrind (fairer
  noise-wise, but the PLAN target is about speed people see, and
  instruction counts don't weigh cache misses); waiting for arrays and
  built-ins to run SunSpider (the ratio is needed now to steer the
  remaining Phase 1 work; the scripts are replaced by real suites in
  Phase 2's `realworld/`); in-process timing for FerroJS only (would
  favour it: QuickJS also pays process start).

## D-116 First interpreter-vs-QuickJS ratio: 8.0× (Phase 1 gate not judged here)
- **Status:** Accepted (autopilot, 2026-12-22; lane G, held branch `hold/1.15`)
- **Measured** (`main` at 073fc6a, 2-core Xeon 2.1 GHz, median of 5):
  geometric mean 8.04× slower than current QuickJS (6.83× against the
  2021 Ubuntu build). Per script: trees 18.3×, objects 16.9×, nbody
  13.0×, fib 11.5×, strings 8.7×, closures 8.4×, sieve 5.9×, bitops
  5.7×, loops 5.4×, exceptions 1.9×; startup 3.5× (5.9 ms vs 1.7 ms).
  Details in `docs/reports/quickjs.md`.
- **The Phase 1 gate** (within 2× of QuickJS on real scripts) is not met
  by `main` and can only be judged on the combined Phase 1 branch, after
  the held lanes are merged; this entry does not claim it either way for
  that branch.
- **Where the time goes** (Callgrind on fib, objects and trees):
  1. Property names are re-read as UTF-16 units on every named get, set
     and global load (`Interp::key`/`name_key` → `string::units`):
     40% of fib (global `fib` lookup), 30–40% of objects and trees. An
     interned key (atom) per name operand, resolved once at load time,
     removes it.
  2. No inline caches: every access does `shape::lookup` (13% of
     objects). ARCHITECTURE.md §7 planned ICs at this point (1.15) in the
     shared stub format; proposed as a task, not built here.
  3. `object::set` goes through a GC scope with allocation checks even
     when the property exists (20–25% of trees and objects).
  4. Bounds-checked cage reads (`Cage::read_u64/u32`), `Heap::cell_size`
     and `Value::kind` are each 3–6% everywhere; malloc/free per call
     frame shows in fib (about 10%).
- **Proposed follow-ups** (for the roadmap once merged; none changes
  D-001/D-002/D-003): 1.18 interned property keys for name operands;
  1.19 monomorphic inline caches for named get/set and global loads in
  the ARCHITECTURE §7 stub format; 1.20 a fast path for `set` on an
  existing own data property (no GC scope); 1.21 call frames without
  heap allocation; then re-measure with `tools/vs-quickjs.sh`.

## D-129 Combining the held Phase 1 lanes: what changed where they meet
- **Status:** Accepted (combine run, 2026-12-24, on `hold/combined`;
  held for John's merge).
- **Choice:**
  - **Header flags:** bit 12 `BOUND` (1.13b), 13 `WRAPPER` (1.13d), 14
    `INTERNALS` (1.14, was 12). Bit 15 is the last free one; 1.12d's
    `ARGS_MAP` and 1.12c's `ARRAY_ITER` both still need a place (the
    second can be an `INTERNALS` tag).
  - **Math** (amends D-120): its functions are unit variants of
    `Builtin`, not one variant with a payload, because the other lanes
    cast `Builtin` to `u32` and use index ranges.
  - **Species** (supersedes D-113 and the species part of D-125): symbols
    exist now, so `Array` and `Promise` have a real `@@species` getter,
    and ArraySpeciesCreate and SpeciesConstructor read it like any
    property. `concat` reads `@@isConcatSpreadable`.
  - **ToObject** in built-ins keeps a new wrapper object as a temporary.
    1.13f's methods were written when ToObject never allocated; on a
    primitive `this` they used a freed cell (found under GC stress).
  - **Classes:** entry frames (calls from built-ins) check class
    constructors and derived results; class elements and `super` use
    `builtins::props`, so symbol, object and index keys work. `GetSuper`
    and `SetSuper` take the super base, read when the reference is made.
  - **Nesting limit:** 300 (1.14's), the lower of the two.
- **Benchmarks:** against `hold/1.13i`'s baseline nothing is more than 3%
  slower. `jobs.promise_chain` is 10.6% above `hold/1.14`'s own count
  (18,595,706 to 20,575,027): `then` now does real property reads for
  `constructor` and `@@species` and goes through the call path that
  unwraps bound functions; the split between the two was not measured.
  Against `main`, the lanes together cost `global_strings` +8.4%,
  `index_grow` +6%, `many_props` +6%, `accessors` and `concat` +4%, each
  step accepted in its own lane (D-072, D-125, D-127).
- **Rejected:** dropping five Test262 ids so that 1.12d could join: that
  is John's call (see `docs/held/COMBINED.md`).

## D-095 Arguments objects: mapped parameters live in the object; lexical `this` in an environment slot
- **Status:** Accepted (autopilot, 2026-12-22; lane D, held for John)
- **Choice:** (task 1.12d) a function whose code (or a nested arrow)
  uses an unresolved `arguments`, or that has a `var arguments`, makes
  its arguments object as its first instruction, before anything writes
  a parameter register: `CreateUnmappedArguments` for strict functions
  and non-simple parameter lists, `CreateMappedArguments` for sloppy
  functions with simple parameter lists. Both are ordinary objects with
  prototype `Object.prototype`: a dense store of exactly argc elements,
  `length` (writable, configurable), and `callee`, the function for a
  mapped object, a %ThrowTypeError% accessor pair otherwise (a new
  built-in; length 0 and name "" non-configurable, not extensible).
  Mapping runs the other way round from the spec's exotic object: a
  mapped parameter has no storage of its own while it is mapped, its
  value is the element, and the function reads and writes it with
  `LoadMappedParam` / `StoreMappedParam` through the object. The object
  has header flag `ARGS_MAP` (bit 12) and, like a function, an internal
  word after its inline slots holding the *parameter map* (a dense
  elements cell of P slots, traced): a hole while parameter i is mapped,
  the parameter's value once it isn't. Parameters past argc start
  unmapped (`undefined`). Only removing an element ends a mapping, so
  `elements::delete` is the only object-model path that looks at the
  map: it copies the element's last value into the slot first. Element
  reads, writes, `in`, enumeration and `length` need no special case and
  cost nothing extra on objects that aren't arguments objects. The
  compiler finds `arguments` uses and arrows' `this` with one AST walk
  (oxc leaves `arguments` unresolved and `this` is no reference); a use
  from an arrow (or a closure using a mapped parameter) puts the object
  in an environment slot of the function's scope after its symbol
  slots, and likewise `this`, which the function binds once in its
  prologue for its arrows. `this` at the top level of a script and in
  arrows outside every function is the global object
  (`LoadGlobalThis`).
- **Why:** the spec's exotic \[\[Get\]\], \[\[Set\]\], \[\[GetOwnProperty\]\],
  \[\[DefineOwnProperty\]\] and \[\[Delete\]\] would put a check on every
  element access of every object, or a new object kind through every
  path of the object model; with the value in the element the aliasing
  is exact and only `delete` (and, later, defining an element as an
  accessor or non-writable) can break it. Parameters of functions that
  don't use `arguments` are untouched (registers, as before).
- **Rejected:** keeping parameters in registers and syncing at every
  element write (needs a hook in every keyed write path); boxing mapped
  parameters in environment cells referenced from the object (the
  object model would still need exotic reads and writes); always
  unmapped objects (wrong for sloppy code, which Test262's harness and
  much web code is).
- **Not supported yet:** repeated parameter names with `arguments`
  (only the last of a name is mapped: needs per-index mapping), assigning
  to `arguments` in a function with mapped parameters (the mapped
  parameters are read through the binding's register), `Symbol.iterator`
  on arguments objects (1.13c). **For 1.13a:** defining an element of a
  mapped arguments object with an accessor or `writable: false`
  descriptor must apply the value and then call `arguments::unmap`
  (§10.4.4.2 steps 5-8); freezing and sealing likewise.

## D-126 Destructuring through bytecode iterator ops; array iterators as flagged objects
- **Status:** Accepted (autopilot, 2026-12-23; task 1.12c, lane D taken
  over, held for John's merge).
- **Choice:** destructuring compiles to ordinary bytecode plus eight new
  ops: `GetIterator` (the Iterator Record in two registers), `IteratorStep`
  / `IteratorSkip` / `IteratorRest` (each with a `done` register that is
  set before the step, so a throw from `next` leaves it true),
  `IteratorClose`, `IteratorCloseOnThrow`, `RequireObjectCoercible`,
  `ToPropertyKey` and `CopyDataProperties`. An array pattern's element
  code is covered by an exception-table entry whose handler closes the
  iterator unless `done` and rethrows (IteratorClose with a throw
  completion); the normal path closes it after the range. Binding
  patterns (declarations, catch, parameters) and assignment patterns
  share one code path (`codegen/destructure.rs`). A function with a
  destructuring parameter initializes every parameter name in order with
  the TDZ marker first (the D-046 path); its arguments object is
  unmapped. An array iterator is an ordinary object with header flag
  `ARRAY_ITER` (bit 13), its kind in bits 14-15 and an internal word like
  a mapped arguments object's: the iterated object (traced; 0 once done)
  and the next index (`u32::MAX` while its closure runs, so a re-entrant
  `next` is GeneratorValidate's `TypeError`). `Array.prototype` gets
  `keys`, `values`, `entries` and `@@iterator`; arguments objects get
  `@@iterator`. Spread now uses the iterator protocol, reading an array
  directly only when that is unobservable (an array with
  `Array.prototype` as prototype, no own `@@iterator`, and the original
  `Array.prototype[@@iterator]` and `%ArrayIteratorPrototype%.next`).
- **Benchmarks:** the baseline is re-measured in this commit. `arguments`
  is about 13% slower (the spec's `@@iterator` own property on every
  arguments object, now inline) and `arrays` about 10% (spread checks
  that iterating an array is unobservable instead of ignoring
  user-defined iterators, which was wrong). `array_grow` was 12% above
  the estimated baseline before any 1.12c code: the merge of 1.12b with
  1.13a/1.13c (the baseline was main plus each branch's change, an
  estimate); 1.13f's append fast path (lane B) removes most of it once
  the branches are combined.
- **Rejected:** a desugaring into calls of the existing property and call
  ops (no way to express the `done` flag's interplay with exceptions
  without new ops anyway, and much larger bytecode); hidden symbol-keyed
  properties for array iterator state (observable through
  `Object.getOwnPropertySymbols`).
- **Known gaps:** strings are not iterable until `%StringIteratorPrototype%`
  (1.13e) and fail cleanly, as does `{...r} = "str"` (ToObject, 1.13d);
  destructuring in `for-in`/`for-of` heads waits for those loops; a
  parameter redeclared by `var` in a body whose parameters have closures
  and patterns is unsupported; array patterns have no fast path like
  spread's (an iterator and a result object per element); closures inside
  catch-parameter patterns are unsupported.

## D-096 Five empty Test262 passes leave the baseline
- **Status:** Accepted (John, 2026-12-23, in his chat). Task 1.12c.
- **Choice:** remove exactly these ids from
  `conformance/test262-baseline.txt` where 1.12d meets 1.13a:
  - `language/eval-code/direct/non-definable-global-var.js:default`
  - `language/eval-code/indirect/non-definable-global-var.js:default`
  - `language/eval-code/indirect/non-definable-global-var.js:strict`
  - `staging/sm/extensions/shareddataview.js:default`
  - `staging/sm/extensions/shareddataview.js:strict`
- **Why:** each file only asserts behind a guard (is the global object
  non-extensible; is there a `SharedArrayBuffer`). On `hold/1.12d` the
  guard was false because `Object` and `SharedArrayBuffer` were missing,
  so they passed without testing anything: copies with a `throw` inside
  the guarded block passed too. With `Object` the guarded code runs and
  needs `eval` and `SharedArrayBuffer`, which don't exist yet.
- **Limits:** a one-time exception for these five ids. The rule against
  shrinking the baseline stands for everything else. They must pass again
  when `eval` and `SharedArrayBuffer` are built.
- **Rejected:** building both features first (holds up 1.12f and 1.12g).

## D-097 Generators: frames saved into an environment cell, resumed by a nested dispatch loop
- **Status:** Accepted (autopilot, 2026-12-24). Task 1.12f (lane D,
  held for John's merge).
- **Choice:** a generator function's call runs its parameter
  initialization (FunctionDeclarationInstantiation, hoisting included)
  in an ordinary frame; then the `GeneratorStart` op makes the
  generator object (OrdinaryCreateFromConstructor with
  %GeneratorPrototype% as fallback) and an `Env` cell sized for the
  frame's header and registers, saves the frame into it and returns the
  generator object (`Flow::Suspend`, a new dispatch-loop flow that, like
  `Flow::Call`, re-reads its instruction's operands). `next`, `return`
  and `throw` copy the frame back to the top of the frame stack as an
  entry frame, write the received value and the resume mode (0 next,
  1 return, 2 throw) into the `Yield` instruction's registers, and run a
  nested dispatch loop (as built-ins calling script code do, D-070)
  until the frame yields again (into the same cell: no allocation per
  yield besides the iterator result), returns or throws. The compiled
  code after each `Yield` acts on the mode: it throws the value where
  the `yield` is or returns it through open `finally` blocks, after
  closing the iterators of array patterns whose elements are being
  evaluated (IteratorClose with a return completion). `yield*` is a
  bytecode loop around `YieldStarStep`, one call of the inner
  iterator's `next`/`throw`/`return` per turn, yielding inner results
  as they are. A generator object is an ordinary object with header
  bit 14 set and bit 13 (`ARRAY_ITER`) clear, and an internal word: the
  saved-frame cell (low half, traced, cleared when done) and
  [[GeneratorState]] (high half). Arguments past the declared
  parameters aren't saved (only parameter initialization reads them).
  Generator bodies have no tail calls (§15.10.2). New intrinsics:
  %GeneratorFunction%, %GeneratorFunction.prototype%,
  %GeneratorPrototype% (`next`, `return`, `throw`, `@@toStringTag`).
- **Why:** the frame layout (D-047) stays exactly as it is while a
  generator runs, so every op, the unwinder and the future JIT tiers
  see ordinary frames; only suspended generators pay, with one copy of
  the frame per suspension. The mode dispatch in bytecode lets
  `finally` and `catch` work through the compiler's existing
  completion routing. The same suspension serves 1.12g (`await`).
- **Rejected:** heap-allocated frames for generator functions (every
  op's register access would need two frame kinds); a CPS/state-machine
  rewrite of the generator body into a switch over resume points (the
  compiler would have to spill every live register and re-enter
  `try` blocks by hand); handling `return` resumes in the runtime (it
  can't run `finally` blocks).
- **Known gaps:** calling %GeneratorFunction% fails cleanly (it needs
  `eval`'s parsing entry points, Phase 2); its [[Prototype]] is
  `Function.prototype` until `%Function%` exists (1.13b); each
  suspension copies the whole register file (cost grows with the
  function's register count); the saved cell keeps a stale copy of the
  frame while the generator runs; computed-key method names stay `""`
  (D-057). `for-of`, which most generator code uses, isn't in any task
  yet.
- **Review:** see the held note (`docs/held/1.12f.md`).

## D-098 The dispatch gate's padding fills the one-byte opcode space
- **Status:** Accepted (autopilot, 2026-12-24). Task 1.12f (lane D,
  held for John's merge). **John: please look at this one**; it changes
  how a gate step is built, though not what it checks.
- **Problem:** opcodes are one byte, and 0xFE and 0xFF are the operand
  width prefixes, so at most 254 ops exist. D-052's `padding-ops`
  feature added exactly 150 unused ops; with 1.12f's four generator ops
  the real op count is 107, and 107 + 150 no longer fits: the padded
  build stops compiling and the dispatch gate can't run. Every lane that
  adds ops hits the same wall (the held lanes together add about 45).
- **Choice:** the padded build fills the opcode space: as many padding
  ops as fit beside the real ones (147 now). The padding test checks
  that all 254 opcode bytes are used and that there are still at least
  100 padding ops. The 1% limit is unchanged. Adding a real op now means
  deleting the last padding op.
- **Why this doesn't weaken the gate:** the padded build is the biggest
  dispatch table one-byte opcodes allow, so the check compares the real
  engine with the worst case it could ever reach. That is at least as
  strong as "+150" was (253 ops before this task). The floor of 100 makes
  sure the comparison still spans a big difference. Once real ops push
  the padding below 100, the opcode space itself has to grow (a page
  prefix), which is a decision of its own.
- **Rejected:** fewer generator ops by folding four into one op that
  switches on an operand (worse code, and it only delays the problem by
  three ops); lowering the 150 to a smaller fixed number (that would
  weaken the check for no reason).

## D-099 Combining 1.12d and 1.14: header bits 13-15 name the internal-word objects
- **Replaced on `hold/combined`:** D-130 and D-131 lay the header flags
  out differently; the bits below are lane D's.
- **Status:** Accepted (autopilot, 2026-12-24). Merge of `hold/1.14`
  into lane D's `hold/1.12g` (1.12g builds on both).
- **Problem:** 1.12d gave mapped arguments objects header bit 12
  (`ARGS_MAP`, D-095); 1.14 gave objects with internal value slots the
  same bit (`INTERNALS`, D-110). Bits 8-15 are all in use.
- **Choice:** `INTERNALS` keeps bit 12. Bits 13-15 become one field for
  the non-function objects with an internal word: bit 13 an array
  iterator (kind in bits 14-15, as in D-126), bit 14 alone a generator
  (D-097), bit 15 alone a mapped arguments object. The checks go through
  `object::is_args_map_header` and `is_generator_header`, which compare
  the whole field. `object::internals` finds the slots after any
  internal word (`HAS_INTERNAL_WORD`), the same rule the tracer uses.
  The merge also takes 1.14's `nested` call path for built-ins (depth
  limit 300, D-111/D-070); a generator resume counts one level.
- **Rejected:** moving arguments objects and iterators onto 1.14's
  internal slots (a rewrite of two held tasks inside a merge); widening
  the header's flag byte (the inline count and shape share the word).
- **Note for John:** the same collision appears whenever `hold/1.12d`
  (or anything built on it) and `hold/1.14` are merged; this entry is
  the resolution.

## D-100 Async functions: the generator suspension, with the promise settled in bytecode
- **Status:** Accepted (autopilot, 2026-12-24). Task 1.12g (lane D,
  held for John's merge). Builds on D-097 (generators) and D-110–D-114
  (promises, task 1.14).
- **Choice:** an async function starts with `AsyncStart`, which makes
  its promise (a new %Promise% object: NewPromiseCapability(%Promise%)
  can't be observed) and a frame object (a generator object no script
  sees, already running). An exception handler around the parameters
  and the body ends in `AsyncReject`, and every return becomes
  `AsyncReturn`: both settle the promise (the resolve function's steps,
  or RejectPromise), mark the frame object done and return the promise.
  `Await` runs PromiseResolve(%Promise%, v) and PerformPromiseThen with
  two new built-in functions (Await Fulfilled / Rejected, internal slot
  tag 10 holding the frame object), then suspends like `Yield`: the frame
  is saved and returns the promise, which only the first part of the call
  has a caller to see. A reaction job resumes the frame with the value
  (mode 0) or the reason (mode 2, thrown where the `await` is). Async
  arrows and methods work the same way; async functions have
  %AsyncFunction.prototype% as prototype, no `prototype`, no
  [[Construct]]. Four new ops (padding ops: 143, D-098).
- **Why:** one suspension mechanism for generators and async functions
  (the frame layout stays ordinary while running); settling in bytecode
  keeps returns through `finally` and throws through `catch` on the
  compiler's existing paths, with no hook in the dispatch loop's return.
- **Rejected:** desugaring to a generator driven by a promise loop in
  script or Rust (extra allocations per await, and an observable `next`
  object); settling the promise in the dispatch loop when the frame
  returns (needs to know which frames are async on every return).
- **Known gaps:** async generators and `for await` aren't compiled
  (unsupported); calling %AsyncFunction% fails cleanly (Phase 2, with
  `eval`); `await` at the top level needs modules. Near a full frame
  stack: an `AsyncReturn` that fails before settling leaves the function
  running (a `catch` around the `return` runs), and a failing
  `AsyncReject` in the first part of a call throws out of the call; deep
  async recursion runs out of heap (an uncatchable out-of-memory stop)
  before the stack fills; every `await` allocates two functions and,
  for a non-promise, a capability.
- **Review fixes (also in task 1.14's code):** an async function's
  promise is settled once; `settle`, the resolve function and the reject
  function reserve their frame stack temporaries before writing
  [[PromiseState]] or [[AlreadyResolved]], so a full stack fails before
  anything changes instead of losing reactions or leaving a promise
  pending for good.

## D-130 Combining 1.12c, 1.12d and 1.12f with the other lanes
- **Status:** Accepted (combine run, 2026-12-24, on `hold/combined`;
  held for John's merge).
- **Choice:**
  - **Object header flags** (amends D-095, D-126, D-097 and D-129): bits
    8-14 are as in D-129 and bit 15 is free. An object has at most 256
    inline slots, so their count now takes bits 16-24 instead of 16-31,
    and the freed bits hold `ARGS_MAP` (26), `ARRAY_ITER` (27),
    `GENERATOR` (28), an array iterator's kind (29-30) and the new
    `ARGUMENTS` (31, every arguments object, for `[object Arguments]`).
    Bits 15 and 25 are free.
  - **`this` in arrows inside classes:** a derived constructor's `this`
    slot starts as the TDZ marker, `super()` fills it, and arrows check
    it. A static block keeps `this` for its arrows like a function. An
    arrow in a field initializer that uses `this` is refused when
    compiling: the initializer function has no scope to keep it in, and
    a scope walk would find the enclosing function's `this` instead.
  - **Mapped arguments** (the step D-095 left to 1.13a): making an
    element non-writable, or freezing the object, ends its mapping; a
    refused `delete` does not.
  - **ToPropertyKey** has one op and one implementation (1.12c's): an
    index stays an int32, nothing is interned.
  - Generator methods work in classes. Object rest patterns read a
    string's characters through its wrapper (1.13d).
  - **Dispatch padding:** 115 real ops now, so D-098's rule leaves 139
    padding ops (its floor is 100). D-098 still waits for John's look.
- **Benchmarks:** the baseline is re-measured. Against the last combine
  `arrays` is +11% and `spread` +4%: D-126's check that iterating an
  array is unobservable. `global_strings` is +16%: the extra
  instructions are in `shape::lookup`, whose code is unchanged; the keys
  of the globals sit at other heap offsets now and collide more in the
  linear probing. That points at the hash (`shape::mix`), worth a look.
- **Rejected:** array iterators and generators as `INTERNALS` objects
  (D-129's idea): a bigger rewrite of two reviewed lanes, with larger
  objects, for bits that were not in use.

## D-131 Combining 1.12g with the other lanes
- **Status:** Accepted (combine run, 2026-12-24, on `hold/combined`;
  held for John's merge).
- **Choice:**
  - **Object header flags:** D-130's layout stands and replaces D-099's.
    Both fix the same collision (`ARGS_MAP` against 1.14's flag); D-130's
    also has room for `BOUND`, `WRAPPER` and `ARGUMENTS`, which lane D's
    branch doesn't have. Mapped arguments, array iterators and generators
    keep one bit each, so no field comparison is needed.
  - **Calls from built-ins:** the combined call path (D-129) stays;
    lane D's `nested` helper was the same path before 1.13b's bound
    functions joined it. The Await functions are Promise built-ins, which
    keep their callee and arguments in temporaries themselves.
  - Async methods work in classes, static ones and `super` included.
  - An anonymous async function that takes its name from a variable or
    property was a constructor with a `prototype` (a bug of the lane's,
    found in this run's review); it is neither now (§15.8.4).
  - **Dispatch padding:** 119 real ops, so D-098's rule leaves 135
    padding ops (its floor is 100).
  - **Property index hash:** a second multiplication (`shape::bucket`).
    With one, the probe count depended on how the atoms lie in the heap:
    `global_strings` moved by +4% to +16% at each combine and by +11%
    here, all of it in `shape::lookup`. In a simulation over evenly
    spaced and random keys the worst average was 5.6 probes per hit
    before and 3.1 now, for a slightly higher mean (1.29 against
    1.14-1.29). `global_strings` is 16% below the last combine;
    `get_large` is +1.7%. This settles the open point in D-130.
- **Benchmarks against `main`** (CI run 51530295483, its own Valgrind):
  12 of 42 are 3% to 8% slower, all lanes' costs added up: `index_grow`
  +7.8%, `global_strings` +7.2% (was +29%), `many_props` +6.9%,
  `concat_index` +6.7%, `concat` +5.5%, `loop_with_calls` +4.8%,
  `accessors` +4.6%, `properties` +3.2%. No single one was traced further
  in this run. CI's bench job therefore fails on this branch.
- **Rejected:** taking only the high bits of the single multiplication
  (faster on this benchmark by luck, up to 10.6 probes per hit in the
  simulation); D-099's shared field for bits 13-15 (two of its three
  bits are taken here).

## D-132 Control-flow and closure benchmarks, with checked results

- **Status:** Accepted (autopilot, 2026-12-24; held on `hold/side-control-bench`, not merged: merge hold)
- **Context:** the instruction-count benchmarks covered plain calls,
  globals, property access, strings, elements, shapes and the GC, but
  nothing timed exceptions, `finally`, closure creation, upvalues,
  recursion or unwinding, all of which are on main (1.6c, 1.6d, 1.10a,
  1.10c). A benchmark whose script throws is still measured and still
  passes the 3% check, timing the wrong thing.
- **Decision:** a new `control` benchmark group (`benches/control.rs`)
  with ten workloads; their sources, sizes and expected results live in
  `ferrojs_bench::control`, and a unit test runs each one and checks the
  number it returns against Node.js. Two are scaling pairs (D-066):
  `throw_catch_n/_2n` (a throw must not get dearer with earlier throws)
  and `deep_unwind_n/_2n` (unwinding 400 vs 800 frames must be linear).
  The group is not part of `tools/dispatch-flat.sh`, which stays on
  `interp`.
- **Rejected:** adding the workloads to `benches/interp.rs` (it is the
  dispatch-flat set; more cases there make that check slower and noisier)
  or to `benches/scaling.rs` (lanes 1.12b and later edit it); checking
  results inside the benchmark (gungraun would count the check).

## D-133 The Test262 runner and its baseline gate are tested end to end
- **Status:** Accepted (autopilot, 2026-12-24)
- **Context:** the conformance number and the "never shrink the
  baseline" rule rest on `ferrojs-test262`: file discovery, the runs each
  test's flags require, the harness prelude, the verdict rules and the
  binary's `--baseline`/`--write-baseline` handling. It had unit tests
  for its parts, but nothing ran the whole path, and nothing checked the
  binary's rule that a run with regressions never rewrites the baseline.
- **Decision:** two integration test files. `tests/suite.rs` builds a
  small fake checkout in a temp directory (29 runs from 19 test files,
  plus fixtures, non-`.js` files and 5 files that must be skipped) and
  runs `run_suite` with a scripted engine, checking every job id, every
  prelude kind, skip counts, `--filter`/`--no-intl`/CanBlock selection,
  verdicts and the per-area and per-feature counts. `tests/baseline_gate.rs`
  runs the real `test262` binary on FerroJS with the gate's arguments
  (same file for both flags) and checks: a regression exits 1 and leaves
  the file byte-for-byte unchanged, even when other tests newly pass; a
  clean run adds new passes and keeps entries it didn't run; a filtered
  run only judges what it ran; a missing baseline file or suite exits 2.
  Both files were checked against mutations of the rules they guard
  (writing the baseline despite regressions; dropping unrun entries):
  each mutation fails at least two tests.
- **Rejected:** a `tempfile` dev-dependency (needs a deny review for a
  few temp directories; `std::env::temp_dir` plus the process id, as
  `ferrojs-cli`'s tests do, is enough); running a slice of the real
  Test262 checkout (slow, needs the network, and its results move as
  the engine grows, so it can't pin exact counts).

## D-128 NamedEvaluation for identifier assignments and parameter defaults
- **Status:** Accepted (autopilot, 2026-12-23; side task on
  `hold/side-function-names`, held under the merge hold)
- **Context:** `x = function () {}`, `x ||= () => {}` (also `&&=`, `??=`)
  and `function f(g = function () {})` left the function's `name` empty;
  the spec names it after the binding (13.15.2 steps 1.c and 5,
  SingleNameBinding in 8.6.3). Object literal keys already did this
  (`property_value`). Task 1.12e names variable declarations, 1.12c
  destructuring defaults; no lane covers the two cases here.
- **Decision:** reuse `property_value` (now also behind
  `named_expr_to`) for the right side of an identifier assignment and
  for a simple parameter's default. A parenthesized target (`(x) = …`)
  is not an IdentifierRef: oxc drops the parentheses, so the target is
  recognised as parenthesized when the assignment starts before its
  identifier (the same test 1.12c uses for pattern defaults).
- **Left:** functions under computed object keys still get `""` (needs
  SetFunctionName at run time); class expressions come with 1.12e.
- **Rejected:** a run-time SetFunctionName op for every assignment (an
  extra op on a hot path where the name is known at compile time).

## D-134 Too-long strings throw a RangeError; the embedding API is fuzzed against a model
- **Status:** Accepted (autopilot, 2026-12-24; side task on hold/side-engine-api)
- **Context:** a concatenation (or a new string) longer than
  `MAX_STRING_UNITS` (2^28 UTF-16 units) still took the interpreter's
  "can't do this yet" path, which throws `undefined` (the CLI printed
  `Uncaught undefined`), although its comment said it would become a
  `RangeError` once error objects existed; they have since 1.10c. Found
  by the new `engine_api` fuzz target. The embedding API (task 1.9,
  D-054) had only the `run_script` target, which checks nothing but the
  absence of panics.
- **Decision:** both length checks throw a `RangeError` ("the string
  would be too long"), as V8 and SpiderMonkey do at their own limits;
  the spec's limit (2^53 - 1 units) can't be reached. The limit itself
  is unchanged. The `engine_api` target runs sequences of operations
  (host functions with chosen behaviors, scripts storing results in
  globals, global `var`/`let`/`const` across scripts, the TDZ, the
  interrupt flag, stack overflow, a too-long string, a full heap,
  optional GC stress) and after each one compares every global with a
  model built from ECMA-262 (PutValue 6.2.5.6, GlobalDeclaration
  Instantiation 16.1.7). Heaps are 2–3.75 MiB: below about 2 MiB the
  built-ins and one error object don't fit. The heap is filled only on
  the 3.75 MiB heap, and an out-of-memory after that stops the checks
  instead of failing: small cells of one size class share 256 KiB chunks
  (D-022), so after one class has filled a 2 MiB heap a chunk pinned by
  a single live cell can't serve another class and an error object may
  not fit (seen: `d0; let d0 = 0;` out of memory after the heap was
  filled with one-property objects). That is the accepted heap design;
  whether small heaps need chunk sharing across classes is for John
  (D-062), not changed here.
- **Rejected:** keeping the silent `undefined` throw until a built-ins
  task (nothing in 1.13 touches concatenation); asserting recovery after
  a full 2 MiB heap (fails by design, see above); one large-cell filler
  instead of linked objects (string doubling never fills the heap:
  ropes stay small and hit the length limit first).

## D-135 Merging the held Phase 1 work into main
- **Status:** Accepted (autopilot, 2026-12-24). John lifted the merge hold
  in his own chat on 2026-12-24 ("Merge everything in the chats you can").
- **Choice:** `main` fast-forwards to `hold/merge-all`: `hold/combined`
  (all 17 Phase 1 lane tasks, D-129 to D-131) with every side branch whose
  held note says "Status: HELD" merged on top (18 branches, D-128 and
  D-132 to D-134 among them). `hold/side-syntax-corpus` was left out: it
  had no held note yet and another run may still be on it.
  - Conflicts were in list files only (bench and Test262 baselines,
    `docs/DECISIONS.md`, the fuzz manifest and lock), except
    `is_js_whitespace`, which `hold/combined` and `hold/side-number-fuzz`
    had both fixed for U+0085; the side branch's explicit Zs list (the
    same set) was kept with its exact non-decimal conversion.
  - `gc_stress` and `gen_script` (written against old `main`) used an
    8-chunk heap, which engine setup no longer fits since the Phase 1
    built-ins: raised to 16 chunks, as D-072 and D-121 did for the others.
  - **Benchmark baseline rewritten** (`rm` + `--write`): 9 of 54
    benchmarks are 4% to 7.5% slower than old `main`, all of them the
    lanes' added costs that D-131 already lists (`index_grow`,
    `global_strings`, `many_props`, `concat`, `loop_with_calls`).
    Tracing them is left to a later run.
  - Test262: 36333 passing (+24020 against old `main`), no regressions.
- **Rejected:** rebasing the held branches onto each other (the rules
  forbid rewriting branches; merge commits keep each branch's history);
  merging the lane branches one by one instead of `hold/combined` (it
  already resolved where they meet, with two independent reviews).

## D-136 Built-in library benchmarks, with checked results

- **Status:** Accepted (autopilot, 2026-12-24; held on `hold/side-builtins-bench`, not merged: merge hold)
- **Context:** Phase 1 added `JSON`, `Array.prototype.sort`, the
  `String.prototype` methods, `Object.keys`/`values`/`entries`/`assign`,
  `Math` and number formatting, but only `push`, `pop`, `join` and the
  callback methods had a benchmark (`scaling`). A slowdown in a built-in's
  own loop, or a `JSON` path that is quadratic in its input, passed the
  gate unseen.
- **Decision:** a new `builtins` benchmark group (`benches/builtins.rs`)
  with ten workloads, built like D-132: sources, sizes and expected
  results live in `ferrojs_bench::builtins`, and a unit test checks each
  result against the number Node.js returns, so a workload that throws
  or reaches an unfinished built-in fails `cargo test` instead of being
  timed. `json_stringify_n/_2n` and `json_parse_n/_2n` are scaling pairs
  (D-066). The group is not part of `tools/dispatch-flat.sh`.
- **Rejected:** pairing the sorts (N log N reads about 2.2x at these
  sizes, which is `MAX_RATIO` itself, so the check would be noise);
  `String.prototype.replace` (unfinished until RegExp, Phase 2); adding
  the workloads to `benches/scaling.rs` or `benches/interp.rs` (same
  reasons as D-132).
- **Seen while measuring (not changed here):** every global name read
  (`Math`, `JSON`, `Object`) goes through `rt_load_name`, which copies the
  name's code units into a fresh `Vec` (`string::units`) and hashes them
  for the script-lexical lookup: about 2,600 instructions per read, half
  the cost of `math`. Keying that lookup by the name's atom needs the
  atoms of lexical bindings kept alive; a later task can take it, with
  these benchmarks to show the gain.
## D-137 One closure-word read per call, arguments on the Rust stack
- **Status:** Accepted (autopilot, 2026-12-24, on `hold/side-call-speed`;
  held for John's merge).
- **Choice:** a call from bytecode reads the callee's closure word
  (template in the low half, environment offset in the high half) once,
  with `Interp::closure_word`, and passes it through `enter` to
  `write_frame` (the body of `push_frame`, which other callers still
  use). Before, `function_word` ran twice per call, each time with a heap
  liveness check. A non-spread call with up to `INLINE_ARGS` (8) arguments
  copies them into a stack array, not a new `Vec`. The word can be passed
  on because nothing allocates between the read and the frame write, the
  heap doesn't move cells (D-002), and the word is fixed when the closure
  is made. A `debug_assert` checks the word matches the callee.
  - The return path still finds the caller's template through
    `template_of` (one liveness check per return). Keeping the template in
    the frame would remove it, but changes the frame layout
    (ARCHITECTURE.md §3), generators and unwinding; left for a task of its
    own.
  - Benchmarks: `loop_with_calls` -14.3%, `recursion` -15.3%, `unwind`
    -16.6%, `deep_unwind_n/_2n` -17%, `upvalues` -9.5%, `closures` -3.8%,
    `accessors` and `arguments` -2.5%; nothing slower. This wins back
    D-131's +4.8% on `loop_with_calls`.
- **Rejected:** a `smallvec` dependency (a 20-line array does it, and no
  new direct dependency); skipping the liveness check in `ferrojs-core`
  (a change to the heap API that guards every handle, for a smaller win).
## D-138 Number::toString takes the even digits on an exact tie
- **Status:** Accepted (autopilot, 2026-12-25), on `hold/side-numfmt-corpus`.
- **Choice:** `ferrojs_bytecode::number::shortest_digits` picks the
  radix-10 digits for Number::toString, `toExponential()` with no
  argument and JSON: the fewest digits that round-trip, the closest of
  those, and on an exact tie the even one, as Note 2 of ECMA-262
  §6.1.6.1.20 recommends and V8 and SpiderMonkey do. Rust's `{:e}` gives
  the shortest closest digits but rounds an exact tie up (52005 / 2^18
  printed `0.19838333129882813`, Node `…812`). A tie needs the exact
  expansion of `x` to have `k + 1` digits ending in 5, with `k` (the
  shortest length) 16 or 17, so it is detected with `u128` arithmetic on
  the double's bits, without formatting the full expansion; everything
  else keeps Rust's digits. The `number_convert` fuzz target checks the
  rule against a reference built from the exact expansion, and
  `value/number_text/to_js_string` measures the cost.
- **Rejected:** keeping Rust's digits (normative text allows any of the
  shortest, but output would differ from every other engine and from
  Node in `tests/diff`); formatting the exact expansion on every call
  (hundreds of digits on a hot path); writing our own Ryu (much more
  code for the same digits).
## D-139 Element writes into a store's room and string + string skip repeated lookups
- **Status:** Accepted (autopilot, 2026-12-25, on `hold/side-grow-speed`;
  held for John's merge).
- **Choice:** two of the slowdowns D-131 and D-135 list, traced with
  Callgrind:
  - `elements::set`: a new element in a hole of a plain dense store
    (below its capacity) is written in place when no non-writable element
    exists yet (D-071's hint) and the object is extensible; for an array
    at or past its length the length must be writable and grows. Before,
    only an array's next index took this path: a plain object grown by
    index looked the element up again (`get_own_property`) and went
    through `put`, which re-read the store. When the fast path has seen a
    hole or an index past a dense store's end, the slow path no longer
    repeats the own lookup either. The checks are the slow path's own
    (OrdinarySet: extensible, no inherited non-writable element, writable
    `length`), so nothing that refused before is accepted now.
  - `concat_values`: when both operands are strings, each cell is looked
    up (and validated) once; the general path looked each up twice
    (length, then again to root it). Short results are still flat
    copies, long ones ropes (D-067), too-long ones a RangeError (D-134).
  - Instruction counts: `index_grow_n` 5,790,309 -> 4,510,426 (-22%),
    `concat_n` 2,454,007 -> 2,101,632 (-14%), `concat_index_n`
    6,003,911 -> 5,651,193 (-6%).
  - New corpus file `tests/diff/objects/element-writes.js` covers the
    refusals (non-extensible objects, non-writable `length`, frozen
    prototypes, sloppy mode) and lengths around the rope threshold.
- **Rejected:** a cheaper unchecked handle in `ferrojs-core` (most of the
  remaining cost is handle validation; a core change needs Miri and a
  review, and isn't needed for these two); caching the last element store
  in the interpreter (state that every store replacement would have to
  invalidate).

## D-140 Merging 46 held side branches into main
- **Status:** Accepted (chat session, 2026-12-29; John said "Merge").
- **Choice:** the 46 `hold/side-*` branches HELD by 2026-12-29 15:50 UTC,
  joined on `hold/side-merge` and gated together. Where they overlapped:
  - ArraySetLength (steps 3-5): three branches fixed it.
    descriptor-corpus's version is kept, because it keeps the array and
    the new length as temporaries while `valueOf` runs;
    array-corpus's did not root them. All three branches' tests stay.
  - Names of functions under computed keys: generator-corpus's version
    (two reviews; also names classes whose static members can't see the
    name) over symbol-corpus's, with conversions-corpus's ToPropertyKey
    before the value.
  - `functions/hoisting.js` came from two branches: bindings-corpus's is
    now `functions/hoisting-scopes.js`.
  - `node-driver.js` splits its input on LF only. Since Node.js 24
    `readline` also ends a line at a raw U+2028 or U+2029, which cut the
    `lexical/` corpus jobs in half and hung them in CI.
- **Benchmarks:** main's baseline is kept as it was. This session's
  toolchain (rustc 1.97) can't write comparable counts, so the next run
  with the baseline's toolchain adds the new benchmarks. Measured against
  `main` on one toolchain, nothing is more than 2% slower. `properties`
  -39%, `accessors` -36%, `object_keys` -25%, `index_grow` -20%.
- **Rejected:** dropping the two `lexical/` files that hung (the tool was
  wrong, not the tests).

## D-141 Merging seven more held side branches into main
- **Status:** Accepted (chat session on Opus 5.6, 2026-12-30; John said
  yes to merging them if they pass together).
- **Choice:** `hold/side-` numeric-corpus, bench-baseline, scaling-traps,
  scaling-more, lastindexof-speed, shift-speed and species-corpus, joined
  on `hold/side-merge-2` and gated together. The three branches that add
  scaling workloads to `scaling.rs` keep all of them.
  `side-private-corpus` and `side-exceptions-corpus` are earlier commits of
  shift-speed and species-corpus, not separate work.
- **Benchmarks:** `side-bench-baseline`'s counts, plus each branch's own new
  benchmarks. Counts the speed fixes lowered are not lowered here; task 2.1
  rewrites the file with the gate's toolchain. `shift_unshift` leaves
  `scaling-known.txt`: with shift-speed's memmove it measures 1.96x.
- **`move_value_bits` and `BARRIER_ACTIVE`** (shift-speed, `ferrojs-core`):
  a run of value slots moves inside one cell with one bounds check, as if
  each had been stored through `write_value_bits`. While
  `NoGc::BARRIER_ACTIVE` is `false` the write barrier returns at once. A
  collector that fills in the barrier must set it, and one that snapshots
  at the beginning must extend `move_value_bits` to pass the overwritten
  values too. This is inside the accepted design (D-022, D-023).

## D-142 Default heap: 1 GiB, with `--heap-size` up to 4 GiB
- **Status:** Accepted (John, 2026-12-30, in his chat). A heap decision, so
  his under D-062; it sets the default that D-002 gave as 4 GB.
- **Choice:** `Options::default()` and the `ferrojs` command both use
  1 GiB (`DEFAULT_HEAP_SIZE`). `--heap-size <size>` sets another limit, at
  most 4 GiB (`MAX_HEAP_SIZE`, the cage). Test262 and the differential
  runner stay at 16 MiB, the size the baseline was recorded with;
  `VmOptions::default()` and the fuzz targets are unchanged. Sizes round up
  to whole 256 KiB chunks.
- **Why:** 16 MiB (from 1.9) stopped a list at about 516,000 numbers.
  Chunks are committed only as they fill: starting the command takes 4 ms
  and 13 MB with 16 MiB, 1 GiB or 4 GiB.
- **Differs from the branch:** `hold/side-heap-size` was built with
  256 MiB for embedding and 4 GiB for the command, quoting a go-ahead from
  John in its own session. His answer in chat, later the same day, was
  1 GiB, so that replaces both numbers. Its held note is kept as history.
- **Known limits:** the heap never gives chunks back (GC design, John's);
  arrays past 2^20 elements turn sparse and become very slow (task 2.2).

## D-143 Phase 2 broken into 68 tasks; chat session outside a monthly review
- **Status:** Accepted (John said yes to writing the list, 2026-12-30).
- **Choice:** `docs/ROADMAP.md` Phase 2, ordered by what real code needs
  first, from a probe of 63 features and Test262's missing runs. Phase
  weights are unchanged, and Phase 2 is still measured by Test262 (D-056).
  Built-ins stay hand-written (D-063); 2.58 tries spec generation on one.
- **Rejected:** counting only in-scope tests now (it would change the
  headline rate John reads; 2.4 brings him the numbers first).
