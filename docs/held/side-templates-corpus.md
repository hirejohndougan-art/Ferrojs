Status: HELD

# Side task: template literal differential corpus

Branch `hold/side-templates-corpus`, based on `origin/main` at 0631f4e
("Record the merge of the held Phase 1 work (D-135); bench baseline").

## What was built

Two new files in the differential corpus (D-013), no engine code changed:

- `tests/diff/basics/templates.js`: untagged template literals. Covers
  ToString of every primitive kind and arrays, the "string" hint
  (toString before valueOf, the reverse of `+`), the toString-to-valueOf
  fallback, `Symbol.toPrimitive` receiving the hint, left-to-right
  evaluation with each substitution converted before the next runs,
  TypeError for a Symbol substitution (earlier side effects kept),
  errors thrown by toString, escapes (`\x`, `\u`, `\u{}`, `\``, `\${`,
  `\0`, line continuation), nesting, templates as computed keys, switch
  cases and comparisons, and building a string in a loop. FerroJS matches
  Node on all of it.
- `tests/diff/basics/tagged-templates.js`: tagged templates and
  `String.raw` (cooked and raw arrays, frozen template objects, one
  object per site, raw substitutions, invalid escapes giving `undefined`
  cooked strings, member tags and `this`, chained tags, evaluation order,
  throwing tags). FerroJS reports tagged templates as not supported yet,
  so the harness counts this file as skipped; once they are built it is
  checked automatically. It is not in `pending.txt` because it is
  skipped, not wrong.

`eval` is not built yet (D-096), so CR / CR LF normalization in template
source is not covered; add it when `eval` lands.

## Gate (run 2026-12-25 on this branch)

- `cargo fmt --all --check`: ok
- `cargo clippy --all-targets -- -D warnings`: ok
- `cargo test --release`: ok, no failures
- Test262: 36333 passing, 0 newly passing, 0 regressions
- jsdiff `--engine node`: 66 files, 66 match
- jsdiff `--engine ferrojs`: 66 files, 56 match, 0 differ, 4 pending,
  6 skipped (the new tagged-templates file is the sixth skip)
- `tools/fuzz.sh smoke`: ok, no crashes
- `tools/bench.sh check --write`: 54 benchmarks, 0 slower than 3%. The
  rewritten baseline differed only by machine noise and was not
  committed, since this branch changes no code.
- `tools/dispatch-flat.sh`: ok
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no nightly here)
- `tools/deny.sh`: advisories, bans, licenses, sources ok

No independent review needed (AUTOPILOT step 10): no `ferrojs-core`,
`unsafe`, GC or JIT change. Decisions: none.
