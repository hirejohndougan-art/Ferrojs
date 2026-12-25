Status: HELD

# side-param-scope: differential corpus for parameter lists

Branch `hold/side-param-scope`, one new file:
`tests/diff/functions/parameters.js` (about 230 lines, about 60 printed
lines). It covers what the corpus did not check in one place:

- default values: left-to-right order, only for `undefined`, a fresh
  evaluation per call, earlier parameters in later defaults, the TDZ for
  a parameter its own or an earlier default reads, outer bindings seen
  instead of body declarations, `var a` copying the parameter, a closure
  in a default writing the parameter, defaults that throw or use `this`
  and `arguments`, recursion in a default;
- `length` with defaults, rest and patterns; rest parameters (also with an
  array pattern);
- object and array patterns in parameters, with defaults at both levels;
  getter order; iterator protocol in array patterns, including the
  `return()` call on early finish and on a throwing default;
- `arguments` mapped for simple lists and unmapped once a default, rest or
  pattern appears; duplicate names in sloppy simple lists;
- arrow functions, generators (defaults run at call time, before the
  first `next`), async functions (a throwing default rejects the promise
  rather than throwing), class constructors, methods and static methods.

Builds on: `main` at 0631f4e (the merged Phase 1 work: 1.12b rest, 1.12d
arguments, 1.12g async, 1.13e iterators). No engine code changed. No
decision needed (none taken; D-125 to D-139 are all used by hold/ branches).

FerroJS matched Node on every line; no bugs found. One case was left out
because FerroJS refuses it at compile time by design (D-046, D-095 known
gaps): a parameter redeclared with `var` in the body while a closure in
the parameters uses it (`function f(a, g = () => a) { var a = 1; }`,
FunctionDeclarationInstantiation step 28's separate body copy). The
compiler reports "not supported by FerroJS yet". That gap has no roadmap
task; worth one in Phase 2 (it needs a second binding for the parameter
when a closure in the parameter list captures it).

## Gate (2026-12-25, this branch)

- `cargo fmt --all --check`: pass
- `cargo clippy --all-targets -- -D warnings`: pass
- `cargo test --release`: pass (448 tests, 0 failed)
- Test262: 36333 passing, 0 newly passing, 0 regressions (baseline
  unchanged)
- jsdiff `--engine node`: 65 files, 65 match
- jsdiff `--engine ferrojs`: 65 files, 56 match, 0 differ, 4 pending,
  5 skipped; `functions/parameters.js` matches
- `tools/fuzz.sh smoke`: pass, no artifacts
- `tools/bench.sh check --write`: pass, 54 benchmarks, none slower than
  3% (counts moved by a few instructions of noise; baseline not
  committed since no code changed)
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped by rule, `ferrojs-core` unchanged
- `tools/deny.sh`: pass

No independent review: no `ferrojs-core`, `unsafe`, GC or JIT change.
