Status: HELD

# Side task: `test262_metadata` fuzz target

Branch `hold/side-meta-fuzz`, built 2026-12-23 by a scheduled autopilot run
during the merge hold. Base: `origin/main` at 073fc6a.

## What was built

A libFuzzer target, `fuzz/fuzz_targets/test262_metadata.rs`, for the
Test262 runner's front-matter parser (`ferrojs-test262::metadata::parse`).
That parser reads outside input (every file of the Test262 checkout), and
a mis-read `flags` or `negative` would silently change what a test checks,
so the gate's rule that outside-input parsers get a fuzz target applies.

The first byte picks a mode:

- **Raw text:** any UTF-8 source. Parsing must not panic, must be
  deterministic, must not change when a comment line is put in front, and
  once the block is found, text after its closing `---*/` must not change
  the answer. Accepted metadata must give at least one run mode
  (`job::modes`).
- **Model:** a random `Metadata` (includes, features, every flag including
  `generated`, an optional `negative`) written as front matter in many YAML
  spellings: flow or block lists (indented or not), empty lists as `[]`,
  null or a missing key, plain / single-quoted / double-quoted scalars with
  `\x` and `\u` escapes and non-ASCII text, block or flow `negative`, keys
  shuffled, unknown keys (`esid`, folded and literal `description`,
  `info`), comments, CRLF line ends, text before and after the block. The
  parser must return exactly that `Metadata`. A quarter of inputs get one
  planted mistake (unknown flag, bad phase, missing type, non-string type,
  scalar where a list belongs, a number in a list) that must come back as
  `MetadataError::Invalid`.

Checked that the target bites: planting a bug in the parser (`generated`
setting `raw`) made it fail within 134 executions. Also probed deep
nesting by hand: yaml-rust2 returns a "recursion limit exceeded" error
instead of overflowing the stack.

Files: `fuzz/fuzz_targets/test262_metadata.rs` (new), `fuzz/Cargo.toml`
(dependency on `ferrojs-test262` and the `[[bin]]` entry), `fuzz/Cargo.lock`
(only additions for the runner's dependencies), `fuzz/README.md` (one
row). No engine code changed; no decision entry needed.

## Builds on

Main's Test262 runner (tasks 1.4/1.10d). Independent of every lane task.
Other side branches also add a `[[bin]]` and README row to the same fuzz
files; combining them is a plain union of those lines.

## Gate (2026-12-23, on this branch)

- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`: pass
- `cargo test --release`: pass
- Test262: **12313** passing runs of 103348, 0 newly passing, 0 regressions
  (suite commit 2e58f87d8350ad51224617a041c6e041d52f8444)
- Differential: node vs node 17/17 match; ferrojs vs node 2 match,
  0 differ, 1 pending, 14 skipped
- `tools/fuzz.sh smoke`: all six targets pass; plus a 900 s run of the new
  target (9.9 M executions, 25,772 corpus units, no crash)
- `tools/bench.sh check --write`: 27 benchmarks, none slower than 3%. The
  rewritten baseline differed from main only by run-to-run noise (no
  engine code changed), so it was not committed, to keep the combine
  conflict-free.
- `tools/dispatch-flat.sh`: pass
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged
- `tools/deny.sh`: advisories, bans, licenses, sources ok

Independent review (AUTOPILOT step 10) not required: no `ferrojs-core`,
`unsafe`, GC or JIT code, task not risky.
