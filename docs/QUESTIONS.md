# Open questions for John

Things waiting on John, and work noted in chat that is not yet in the
roadmap. Written 2026-11-30 from a chat session that made no code
changes. Remove an item once it is answered or moved into
`docs/ROADMAP.md`.

## State when this was written

- Last merged task: 1.10b (2026-11-25). Next: 1.10c (error objects and a
  minimal `String()`), then 1.10d (Test262 runner on the real engine).
- The scheduled runs were paused from about 2026-11-25/26 until
  2026-12-22, when they resumed (so question 1 below is answered).
- Due at the next run: the weekly report (first run after Sunday
  2026-11-29) and the monthly review (first run on or after 2026-12-01).

## Questions

1. ~~**Restart the scheduled runs?**~~ Answered: runs resumed on
   2026-12-22.
2. **Does D-058 (Opus 5.5 only, never `fable`) cover chat sessions too?**
   A chat on Fable 5.2 was asked to continue the project on 2026-11-30
   and stopped rather than write engine code against the rule. Blocks
   doing roadmap tasks from chat on that model.
3. **Keep the repo public?** It was made public on 2026-11-24 so the CI
   Miri job could run. Blocks nothing; open since then.

## To add to the roadmap: Actor/Critic review loop

From Confluent's Kafka-to-Rust translation
(https://thenewstack.io/confluent-kafka-rust-agents/). Not started.
Needs entries in `docs/ROADMAP.md` and a change to `docs/AUTOPILOT.md`
(which only a monthly review may edit, so the December review should
take this up).

- [ ] **Spec-step Critic.** For each ECMAScript operation changed, the
  Critic goes through the spec's numbered algorithm steps one by one
  against the Rust code and flags missing steps, steps in the wrong
  order, and missing throws.
- [ ] **Loop until clean.** For `ferrojs-core` and risky work, the Actor
  revises until the Critic has no findings. Cap at 3 rounds; if findings
  remain, mark the task stuck `[!]` with a note.
- [ ] **Performance gate.** Add a small benchmark check so code that
  passes Test262 but is slow (strings built in a loop, GC stalls) fails
  the gate. The Critic also looks for performance problems.
- [ ] **No test-specific hacks.** The Critic flags code that
  special-cases Test262 tests instead of following the spec.
- [ ] **Flag big design decisions for John.** Changes to value
  representation, GC design or JIT architecture get marked
  (needs John) instead of decided by the autopilot.

Use the full loop only for core and risky work; ordinary tasks keep the
single review pass.

## Watch

- Nothing open. (The `ferrojs-core` heap stress test failure seen in
  1.10b and the 2026-12-06 macOS run was a nondeterministic test, fixed
  2026-12-22.)
