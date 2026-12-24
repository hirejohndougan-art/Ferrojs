Status: HELD

# Side task: `bytecode_asm` fuzz target

Branch `hold/side-asm-fuzz`, built on `origin/main` at 073fc6a by the
scheduled autopilot run of 2026-12-24 03:12 UTC, under John's merge hold;
not merged, no pull request.

## Why

No lane task was stopped: every lane branch is HELD except 1.12c, which is
STUCK on John's baseline question, and 1.12f and 1.12g, which wait on it.
So this run took a side task. The bytecode assembler
(`Assembler::finish_with_labels` in `ferrojs-bytecode/src/encode.rs`) lays
out every function the compiler emits, widening jump offsets to a fixed
point, but no fuzz target drove it: `bytecode_verify` starts from raw bytes
and never goes through labels or widening. Existing tests cover a few
hand-picked layouts.

## What was built

- `fuzz/fuzz_targets/bytecode_asm.rs`: a random stream of instructions
  (any op from `Opcode::ALL`, operands chosen from `OpInfo::operands`,
  values at and around the 8-, 16- and 32-bit boundaries), runs of up to
  4,000 copies of one instruction so jump offsets pass 8 and 16 bits, and
  up to 24 labels bound at random points (some never, some after the last
  instruction). It checks against a plain model:
  - a jump to a label that was never bound gives `UnboundLabel` for the
    first such operand in instruction order;
  - otherwise the code decodes to exactly the emitted instructions (ops and
    every operand value, `EnvSlot` included);
  - every jump offset lands on the first byte of the instruction its label
    was bound to, or on the end of the code;
  - the label table (and `label_offset`) holds those offsets, `None` for
    unbound labels;
  - the code equals the narrowest encoding of the decoded instructions.
    Widening only makes distances longer, so the fixed point never leaves
    an instruction wider than its final operands need.
- `fuzz/Cargo.toml` entry and a line in `fuzz/README.md`. No new
  dependencies; `fuzz/Cargo.lock` is unchanged.

Checked that it bites: with the assembler changed to never widen a jump to
`ExtraWide`, the target failed ("jump to L0 lands off target") after 866
inputs. 120 seconds on the real assembler: 156,775 inputs, no failure.

No library code changed, so no independent review is required (step 10)
and Miri is not needed (`ferrojs-core` unchanged). No decision entry.

## Gate (on this branch)

- `cargo fmt --all --check` (and in `fuzz/`), `cargo clippy --all-targets
  -- -D warnings`, `cargo test --release`: pass.
- Test262: 12313 passing, 0 newly passing, 0 regressions (baseline
  unchanged).
- Differential: node vs node 17/17 match; ferrojs vs node 2 match, 0
  differ, 1 pending, 14 skipped (same as main).
- `tools/fuzz.sh smoke`: every target, including `bytecode_asm`, ran 10 s
  without a crash.
- `tools/bench.sh check --write`: 27 benchmarks, 0 slower than 3%, 0
  missing. The only changes were run-to-run noise (under 0.02%); since no
  library code changed, the rewritten baseline was not committed, to keep
  this branch from conflicting with the lanes.
- `tools/dispatch-flat.sh`: pass (every count within 1%).
- `tools/miri.sh`: skipped, `ferrojs-core` unchanged (no nightly here).
- `tools/deny.sh`: advisories, bans, licenses, sources ok.
