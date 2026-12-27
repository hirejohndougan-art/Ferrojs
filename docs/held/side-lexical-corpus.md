Status: HELD

# Side task: lexical-grammar differential corpus (`hold/side-lexical-corpus`)

## What was built

Differential corpus files for the lexical grammar (ECMA-262 §11-12), all
matching Node.js on FerroJS. Test files only; no engine code changed.

`tests/diff/lexical/`:

- `asi.js`: automatic semicolon insertion and the restricted productions
  (`return`, postfix `++`/`--`, `break`/`continue` labels, `yield`), the
  places where the next line continues the expression (`+`, `[`, `.`, `/`,
  call, `?:`, `<`), ASI through comments that contain a line terminator,
  `let`/`get`/`set`/`async` followed by a newline.
- `literals.js`: every numeric literal form (exponent, hex/octal/binary,
  numeric separators, legacy octal and `08`/`09.5`, values at the double
  limits), numeric literals as property keys and their canonical strings,
  duplicate keys spelled differently, member access on number literals,
  every string escape (`\x`, `\u`, `\u{}`, legacy octal, `\8`/`\9`,
  identity escapes), raw U+2028/U+2029 in strings and templates, line
  continuations with LF, LS and PS, template escapes and nested braces,
  array-index keys at 2^32 - 2.
- `identifiers.js`: Unicode and astral identifier letters, ZWNJ/ZWJ,
  `\u` and `\u{}` escapes naming the same binding, escaped property names,
  shorthand properties and labels; every reserved word as a property
  name, method, accessor and class member; contextual keywords (`let`,
  `yield`, `async`, `of`, `get`, `set`, `static`, `await`, `implements`)
  as variables, parameters and labels; NFC vs NFD names stay distinct.
- `comments-whitespace.js`: every WhiteSpace code point (TAB, VT, FF,
  NBSP, BOM, Zs) written raw between tokens; LS and PS ending line
  comments, triggering ASI after `return` and blocking postfix `++`;
  comments in unusual positions; Annex B HTML-like comments (`<!--`,
  `-->` at line start, after multi-line block comments, indented) and
  mid-line `x --> 0`.
- `directives.js`: directive prologues: only an exact unescaped
  `'use strict'` counts (escapes, line continuation, parentheses, template,
  comma, member, `+` continued on the next line all do not); inheritance
  into nested functions and arrows; class bodies; observable effects on
  frozen-property assignment and `arguments` mapping.

`tests/diff/errors/` (parse-phase SyntaxError, nothing printed):
`syntax-throw-newline.js`, `syntax-strict-octal.js`,
`syntax-strict-octal-escape.js`, `syntax-numeric-separator.js`,
`syntax-escaped-keyword.js`, `syntax-arrow-newline.js`,
`syntax-bad-unicode-escape.js`, `syntax-ident-after-number.js`.

No engine bugs were found: oxc's lexer and FerroJS's literal-to-value
conversion agree with Node on everything tested. The corpus guards them
against regressions (for example an oxc upgrade, D-018).

Left out because FerroJS can't run them yet (each would make a whole
file "skipped"): `eval`/`Function` (needed for per-case early-error
checks), optional chaining, tagged templates and `String.raw`, `for-in`,
`for-of`, `__proto__` in object literals, strings with lone surrogates.
When those land, the early-error cases can move from one-file-each under
`errors/` to `eval`-based tables.

## What it builds on

`main` at 0631f4e (the merged Phase 1 work, D-135). Touches only new
files under `tests/diff/`, so it should not conflict with any lane or
side branch.

## Gate (2026-12-27, on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --release`: pass
- Test262: 36333 passing, 0 newly passing, 0 regressions (baseline unchanged)
- `jsdiff --engine node tests/diff`: 77 files, 77 match
- `jsdiff --engine ferrojs tests/diff`: 68 match, 0 differ, 4 pending,
  5 skipped (all 13 new files match)
- `tools/fuzz.sh smoke`: pass
- `tools/bench.sh check --write`: 54 benchmarks, 0 slower than 3%; the
  rewritten baseline differed only by measurement noise (under 0.06%) with
  no code change, so it is not committed
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no CI Miri needed)
- `tools/deny.sh`: advisories, bans, licenses, sources ok

No independent review: test files only, nothing on AUTOPILOT.md step 10's
list. Decisions: none.
