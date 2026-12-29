# Open questions for John

Things waiting on John, and work noted in chat that is not yet in the
roadmap. Written 2026-11-30 from a chat session that made no code
changes. Remove an item once it is answered or moved into
`docs/ROADMAP.md`.

## State (updated 2026-12-29)

- Phase 1 is done (50 of 50; merged 2026-12-24, D-135). 46 side branches
  merged 2026-12-29 (D-140). Next: break Phase 2 into tasks.
- The Phase 1 speed goal (within 2x of QuickJS) is not confirmed: the last
  measurement, before the Phase 1 merge, was about 8x slower (D-116).
- Design changes that need John (D-062) are listed here under
  Questions when a run proposes one. None yet.

## Questions

1. ~~**Restart the scheduled runs?**~~ Answered: runs resumed on
   2026-12-22.
2. **Does D-058 (Opus 5.5 only, never `fable`) cover chat sessions too?**
   A chat on Fable 5.2 was asked to continue the project on 2026-11-30
   and stopped rather than write engine code against the rule. Blocks
   doing roadmap tasks from chat on that model.
3. **Keep the repo public?** It was made public on 2026-11-24 so the CI
   Miri job could run. Blocks nothing; open since then.

## Moved out

- The Actor/Critic review loop items were taken up by the December 2026
  monthly review: `docs/AUTOPILOT.md` steps 2, 4, 7 and 10, decision
  D-062, roadmap task 1.16.

## Watch

- The macOS and Windows jobs have not passed since the 2026-12-22 fix;
  a `workflow_dispatch` run on `main` was started after the December
  review to check them. (The `ferrojs-core` heap stress test failure seen in
  1.10b and the 2026-12-06 macOS run was a nondeterministic test, fixed
  2026-12-22.)
