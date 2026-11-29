# Handoff: the fork is ruled, the plan is filed, and stage 1 is under way

*2026-11-29, end of session 15 (the main thread ran on Fable; agents were Fable and Sonnet, blind legs Sonnet, Haiku and, at Ben's word, Fable; no Opus). Picks up after [the contracts handoff](2026-11-29-handoff-contracts-trial-and-direction.md). This session's commits are `b0bc6b7..` HEAD. Ben was present all session.*

## Needs Ben's eyes

1. **The spelling of a tree** ([the paper dogfood](2026-11-29-shape-dogfood-findings.md), "For Ben"). All three legs nested the structure; both Sonnet legs wrote a literal and the Haiku leg wrote calls. The integrator recommends building the shape literal first, then designing the call form properly and dogfooding it again. He would pick the literal alone if a second spelling of every tree is too much surface.
2. **Nine issues from two reviews**, one of them high: `j1ANbZ`, a build-time param whose value fits its declaration but does not build is taken by the render check's judge and throws at run time. Fixing it means deciding whether the judge builds.
3. **Two questions still open in [the direction note](2026-11-29-workbench-in-workbench-direction.md)**: whether a tool's own interface is ever written in the workbench language (all twelve probe legs assumed not), and whether a workbench for workbench designs plays the design live. Stage 5 waits on both.

## Ruled this session (Ben)

- **The fork goes ahead**: the Definition API hosts a language whose values are Programs. "Okay, let's go ahead on it." [The spike](2026-11-29-workbench-as-a-dialect-spike.md), ruling 8; its rulings 4, 5 and 7 now take effect.
- **A layout tree is reopened** (ruling 9): tree or flat is the language designer's choice, not what the API cannot say. "I like your take."
- **Blind legs that design or build a language get the kit's own documents**, as earlier trial arms did. "I'm not sure why we discarded our own DSL instructions." Saved as a memory.
- **On [the recursive shape draft](2026-11-29-recursive-shape-draft.md)** ("Yes, sounds good"): its answers on questions 2 to 5, and a paper dogfood with both spellings before anything is built.

## What happened

1. **The design probe** (`b0bc6b7`, `e6aa944`; [findings](2026-11-29-workbench-design-probe-findings.md)): twelve blind legs, Sonnet, Haiku and Fable on four arms. The three kit legs each built a workbench client language that checks clean on the real kit, and each lost the layout tree and value references to what the API could not say.
2. **The plan** (`76e2d6a`; [the workbench language plan](2026-11-29-workbench-language-plan.md)), imported under root `IE76tR`.
3. **Stage 1's small gaps and documentation** (`752c7d7`, leaves `YCX3zB` and `fatGqH`): a check's `at`, `above` and `below`, `rest(spec, { min })`, `defineDialect({ name })`; the pages teach a `ref()` inside a shape. A fresh Haiku given only the pages found it.
4. **The recursive shape draft** (`3195bcc`), its rulings and packet (`af46195`), and its paper dogfood (`ef313cc`).
5. **The host inventory** (`55a414e`, leaf `W2kMis`; [the inventory](2026-11-29-host-inventory.md)): 70 host decisions, 21 facts and 18 actions a tool-as-a-part needs. It corrected the direction note's line count (3,857, not 4,300) and found issue `43varg`.
6. **The independent review of `15c2e8a`** that the last handoff asked for first: the judge and the run-time path agreed on 25,000 generated events, but the check still has false passes. One fixed (`860d631`), six filed.

## Decisions made by the integrator

- **The first three probe arms hid the kit**, to avoid anchoring. Ben corrected it; the `kit` arm is the one that counts. Passed over at the time: prompting as every earlier trial had.
- **The probe's packages were descriptions, not files.** He would pick real packages to test the "cannot read a package's declarations" wall directly.
- **A new `job` root was created without asking** (the rule says to ask). The first one auto-closed with its only leaf; the plan's root replaced it.
- **The stage 2 design draft (`hovFva`) was not dispatched**, so it can be written with the shape draft and the inventory in hand. He would dispatch it at once if stage 2 should not wait.
- **The reviewer had no `job` leaf**; its findings are issues found in `wBZMvp`.
- **The shape draft's probes went to `scripts/shape-probes`**, not the gitignored `local/` the brief named, so the draft's reproduce command travels with the repository.
- **The paper dogfood's call form was written by the integrator** from the draft's one-line sketch. A leg found a hole in it; the findings say so.

## Review

- **Reviewed independently:** `15c2e8a` (`wBZMvp`, labeled). Findings: `j1ANbZ` (high), `bT7OZm`, `72sFJb`, `kyX0WI`, `bm7IOu`, `04M7fS`; one fixed in this session's last code commit. The integrator did not rerun the reviewer's probes (`local/w009-verify`, gitignored).
- **Unreviewed beyond the integrator's read of the squash diff:** `752c7d7` (about 100 lines of kit/define and 195 of tests). `review.md` asks for a fresh reviewer before stage 1 builds on it; it is the first thing to review next session. Known soft spot: the agent's bounds and `rest` tests were first red only because `defineDialect({ name })` was refused.
- **Not code, read by the integrator only:** the probe's and the dogfood's findings, the plan, the inventory (its 70 rows were not verified; `widgets.js` and `view-fuzz.js` were outlined by its author, not read whole).
- **Harnesses with no tests:** `scripts/workbench-design-probe/run.sh`, `scripts/shape-dogfood/run.sh`.

## Prerelease

`npm run test:prerelease` at HEAD before this handoff: 21 tests, 21 pass, 62 s. The fast suite is 3,913 tests in about 20 s.

## Open

- `job ls` under `IE76tR`: `DhdhAm` (the shape draft; waits on item 1 above), then `jA3o7s` (build the shape), `7DHAxL` (the stage 1 dogfood) and the tree-or-flat decision (`mfCMDO`); `hovFva` (the stage 2 draft); `lkhMRx` (the deletion plan); stages 3 and 5 as placeholders.
- Issues new this session: `43varg` (a glue edit of only a `.frame` edge or a wire's options is accepted and not run; not confirmed by the integrator) and the review's six. From before: see the last handoff.
- From the shape dogfood, for the build leaf: `listOf(shape, { min })`; "each declared name used exactly once"; a walker over a nested value; an error at a nested node; whether an object shape refuses unknown keys.
- From the gaps agent: an option after a `rest()` is moderate work (D015 and `matchArgs`), not built.
- `job orient` still points at `wCaxl0` (the CPU tier decision, on hold by Ben's ruling).
- Kept under `local/` (gitignored): `w009-verify`, `host-inventory-probes`, and last session's `w009-probes`.

## Next

1. **A fresh reviewer on `752c7d7`**, given the code and `kit/define/README.md`, not this summary.
2. **Ben's answer on the tree's spelling**, then detail and dispatch `jA3o7s` from the draft's rulings and the dogfood's list.
3. **Write the stage 2 draft (`hovFva`)**, with the inventory's "nothing outlives a run" and the Haiku doc check's "nothing checks the port" as inputs.
4. **`j1ANbZ`**: write the probe as a red test, then bring Ben the decision (the judge builds, or the event path catches and reverts).
5. **The deletion plan (`lkhMRx`)**, which stage 3 waits on.
