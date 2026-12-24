Status: HELD

# Side task: `gen_script` fuzz target

Branch: `hold/side-gen-fuzz` (from `origin/main` at 073fc6a). Built by a
scheduled autopilot run on 2026-12-23 under John's merge hold; not merged.
Every lane task was HELD or STUCK when this run started (1.12c is STUCK on
John's question; 1.12f and 1.12g wait on it), so it took a side task
(prompt step 3b).

## What was built

- `fuzz/fuzz_targets/gen_script.rs`: a grammar-based libFuzzer target.
  Random bytes almost never parse, so `run_script` mostly exercises the
  parser's error paths; this target turns the input into a *valid*
  script from a grammar of what `main` supports: `let` bindings, number
  and string literals (including -0, NaN, int32 edges, non-ASCII),
  every binary, logical, conditional, unary and compound-assignment
  operator, `typeof`/`void`, `++`/`--`, object literals with computed
  keys, property reads, writes and `delete`, function declarations,
  function expressions and arrows (often called at once, as closures over
  loop counters), `new` and `instanceof`, `if`, bounded `for` and `while`
  loops with `break`/`continue`, `try`/`catch`/`finally`, and `throw` of
  plain values and `Error`/`TypeError` objects. Most top-level
  statements are wrapped in a `try` that prints what they throw, so one
  throw doesn't end the script.
- Choices come from the input bytes first and then from a xorshift
  generator seeded with the input's hash, so libFuzzer's short early
  inputs still give full-size scripts while each byte of a longer input
  steers one choice.
- **The oracle:** each script runs on three fresh engines (a 32-chunk
  heap, an 8-chunk heap where collections happen mid-script, and GC
  stress, which collects before every allocation and runs the heap
  verifier, as fuzz builds have debug assertions on). Collecting garbage
  must never change behaviour, so printed lines (numbers compared by bit
  pattern, so NaN and -0 are exact) and the outcome (normal end, syntax
  error, or the uncaught value with its name and message) must match.
  Runs that end `Terminated` (200 ms watchdog) or `OutOfMemory` are not
  compared. Bytecode the compiler emits that its own verifier rejects
  fails at once. `GEN_SCRIPT_DUMP=1` prints each script and its outcomes.
- `fuzz/Cargo.toml` (`[[bin]]` entry) and `fuzz/README.md` (table row). No
  new dependencies; `fuzz/Cargo.lock` is unchanged.

Of 879 corpus scripts after a minute: 58% end normally, 42% end with an
escaped uncaught error, under 0.2% are skipped; median 8 printed lines
per script. A 12-minute run in total (about 26,000 scripts, each run
three ways) found no difference, panic or verifier failure.

## What it builds on

The embedding API (`ferrojs::Engine`, task 1.9) and the GC stress and
heap-verifier modes of `ferrojs-core` (1.3a). No engine code changed.

## Merging note

The other side branches (`side-heap-fuzz`, `side-number-fuzz`,
`side-object-fuzz`, `side-rope-fuzz`) also append a `[[bin]]` to
`fuzz/Cargo.toml` and a row to `fuzz/README.md`; keep every entry when
combining. Once lanes 1.12b–1.13i land, the grammar can grow (array
literals, spread, destructuring, classes, built-ins) to cover them.

## Gate

All steps pass on this branch: fmt, clippy, `cargo test --release`,
Test262, the differential runs (node and ferrojs), fuzz smoke (all
targets, including `gen_script`), bench check (27 benchmarks, none slower
than 3%; the baseline was not rewritten, since only noise moved),
dispatch-flat, Miri (skipped: no nightly here, and `ferrojs-core` is
unchanged against `origin/main`), and cargo-deny.
No independent review: the change is a fuzz target only, outside
`ferrojs-core`, `unsafe`, the GC and the JIT (AUTOPILOT.md step 10).
No decision entry was needed.

Test262: 12313 passing (no change, no regressions).
