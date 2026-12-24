Status: HELD

# Side task: embedding-API fuzz target, and too-long strings throw a RangeError (hold/side-engine-api, D-134)

Run of 2026-12-24 (scheduled autopilot, merge hold, fired 09:12
Central). Every lane task (1.12b–g, 1.13a–i, 1.14, 1.15) was already
HELD and none had a stale "lane stopped" commit without a held file, so
no lane needed taking over; this run took a side task: a fuzz target for
the embedding API, which only had a no-panic target.

## What was built

- `fuzz/fuzz_targets/engine_api.rs` (+ `[[bin]]` in `fuzz/Cargo.toml`, a
  row in `fuzz/README.md`): libFuzzer target driven by an `arbitrary`
  sequence of up to 24 operations on one `Engine` (8 with GC stress, one
  input in eight):
  - `Register`: host function `h0..h2` that returns a primitive, throws a
    primitive, echoes argument n, returns an object/function (which must
    throw in the script), or logs its arguments;
  - `Call`: `gT = hS(args)` with primitive, object and function
    arguments, optionally in `try/catch`; checks the result or the
    uncaught error (value, name, message) and that logged arguments came
    through unchanged (NaN, -0, quotes, line terminators, astral
    characters, NUL);
  - `Declare`/`Assign`/`Tdz`: global `var`/`let`/`const` across scripts,
    with the redeclaration `SyntaxError`, assignment to a `const`
    (`TypeError`) and a binding that stays in the TDZ for good
    (`ReferenceError`, reads as absent);
  - `Overflow` (`RangeError`, caught or not), `LongString` (doubling until
    too long: `RangeError`), `Interrupt` (flag set: `Terminated`, then
    cleared), `Exhaust` (fill the heap from a function: `OutOfMemory`,
    then carry on), `Raw` (any text; the model stops after it).
  After every operation, every `hN`, `gN` and `dN` global is compared with
  the model through `Engine::global`, so a value lost at the boundary, a
  missed root during a host call under GC stress, or state left behind by
  an out-of-memory, overflow or interrupt fails the input.
  Mutation checks: planting a wrong expectation (const assignment, NaN
  equality) is caught within seconds.
- `crates/ferrojs-vm/src/interp.rs`: the bug the target found. A string
  longer than `MAX_STRING_UNITS` (2^28 units) threw the internal "not
  supported yet" `undefined` (CLI: `Uncaught undefined`); both checks now
  throw a catchable `RangeError` via a `#[cold]` helper. Matches Node.js
  on the same script.
- `crates/ferrojs/tests/string_limit.rs`: regression tests (caught, with
  and without GC stress; uncaught, with the engine usable afterwards).
  They fail without the fix.
- `docs/DECISIONS.md`: D-134.
- `conformance/bench-baseline.txt`: rewritten by `tools/bench.sh check
  --write` (counts moved by at most 0.11%).

## What it builds on

origin/main at 073fc6a. Touches the fuzz crate, one new test file, the
two length checks plus one helper in `ferrojs-vm/src/interp.rs` (lanes
change this file a lot; the hunks are small: `concat_values` and
`make_string`, which `hold/combined` still has unchanged), the bench
baseline and docs. No `ferrojs-core`, no `unsafe`, no GC change, so no
independent review was needed (AUTOPILOT step 10).

Combining: `fuzz/Cargo.toml` and `fuzz/README.md` get one appended entry
each, like the other side fuzz branches. Once built-ins from the lanes
land, the target still holds (it uses only literals, `try/catch`,
functions and globals named `h*`, `g*`, `d*`, `r`, `s`).

Note: the first checkpoint was pushed as `hold/side-syntax-corpus` (an
abandoned first idea's name). The proxy refused deleting it; it points at
an early commit of this branch and has no held file. Ignore it.

## Gate (all on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -D warnings`: ok
- `cargo test --release`: all pass
- Test262: **12,313 passing**, 0 newly passing, 0 regressions
- `jsdiff --engine node`: 17/17 match; `--engine ferrojs`: 2 match,
  1 pending (basics/arithmetic.js, 1.13a), 14 skipped, 0 differ
- `tools/fuzz.sh smoke`: every target 10 s, no crash (engine_api: about
  4,000 inputs from empty); plus about 30 minutes of longer engine_api
  runs, no failure after the fixes above
- `tools/bench.sh check --write`: 27 benchmarks, none slower than 3%
- `tools/dispatch-flat.sh`: ok (largest move 0.03%)
- `tools/miri.sh`: skipped, valid: no nightly here and `ferrojs-core`
  unchanged against origin/main
- `tools/deny.sh`: advisories, bans, licenses, sources ok

## For John (heap design, D-062: noted, not changed)

On a 2 MiB heap, after a script fills the heap with one-property objects,
`d0; let d0 = 0;` runs out of memory although a fresh engine of that size
runs it, and the dead objects are all collected (the same number fit
again). Small cells of one size class share 256 KiB chunks (D-022); a
chunk still holding one live cell can't serve another class, and a 2 MiB
heap has only a handful of chunks. From 9 chunks (2.25 MiB) up it didn't
happen. Harmless at default heap sizes; worth knowing if small embedded
heaps matter. Also seen: doubling a string to 2^28 units with an `s < "b"` each step
took 1.3 s in total against microseconds without the comparison, so
relational comparison seems to walk the whole rope;
`hold/side-string-compare` may already address it (not checked here).
