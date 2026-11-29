# Handoff: the record's contracts, a sound render check, the workbench trial, and a direction

*2026-11-29, end of session 14 (the main thread ran on Fable; agents were Fable and Sonnet, blind legs Sonnet and Haiku, no Opus at Ben's word). Picks up after [the views handoff](2026-11-29-handoff-views-have-the-page-and-render.md). This session's commits are `b3f2aaa..` HEAD. Ben was present all session.*

## Needs Ben's eyes

1. **The fork (the spike's question 3) and the direction behind it.** [The trial](2026-11-29-workbench-trial-findings.md) found no difference in ease and recommended parking the workbench Dialect. Ben then gave a different reason to go ahead (dogfooding the DSL concept; a headless core with the environment itself composed in the workbench language), recorded in [the direction note](2026-11-29-workbench-in-workbench-direction.md) with three questions. **The integrator reads this as "go ahead" and has not acted on that reading**: nothing is filed, and the trial findings' recommendation stands uncorrected until he confirms.
2. **Pause and the lock hold nothing under clock none** (`3epoOL`, the integrator's decision, documented and pinned). He would pick holding inputs if a locked page must stay inert until its first gesture even on a timeless workbench.
3. **The deletion plan** (Draw, layers, the canvas stage) is still not written, and its parent `uskwCu` auto-closed when its last leaf did. It has no home in `job`.

## Ruled this session (Ben)

- [The spike's](2026-11-29-workbench-as-a-dialect-spike.md) questions 1, 2, 4, 5: one file per workbench; a part's name is an identifier; nesting parked ([backlog](backlog.md)); `compose()` retires outright if the fork goes ahead. The fork's bar: "Let's talk about the bar after we have the results."
- Clock none, "Okay sounds good for now": inputs are counted, not timed (a wall clock source is in the backlog); the page still paints on display frames (paint on demand is in the backlog); the Controls table stays keyed by view.

## What happened

1. **`XOeVvW`** (`5aa7dde`): a part-local Control's record is refused by its seam (N012), also when the seam is missing or unreadable. "Unplayable in a preset" was a fuzzer fault (it looked for `page.out.<control>`, the page names such a Control `<part>.<control>`). The blind Haiku render record now checks clean, unchanged.
2. **`y0oBwd`** (`9e35c53`): the composed record carries `clock` (`.clock("display" | "none")`, display by default; S122, S123, N016) and `viewControls` (by view, each declared Control and the page Control it plays, or null). kit/run, kit/page and the host read them.
3. **Its independent review**: sound with gaps; replay, rewind and display parity held; 22 of 25 mutations caught. The gaps are closed in `544482e` (`3epoOL`): the two weak tests bite, the status line under none reads `after N inputs`, the "derives nothing" wording is exact.
4. **An independent review of `e7dd98a`'s W009**: unsound as a fail-closed check (seven classes of false pass, three false refusals). Fixed at the root in `15c2e8a` (`wBZMvp`): the check builds each event a view's markup can send with the shell's own functions and asks `session.viewJudge`, built from the same pieces as `viewEvent`. W010 is new. The recorded Sonnet render leg's `wb-edit` inputs are now judged, and both legs recheck clean.
5. **The one-file workbench Program** (`9dabea4`, spike folder only): parts as values, ports as handles, the kit's own `name()` and `ref()`. Ten workarounds, about 100 lines, are the measured cost; the larger wall is that `run` refuses a second Program in one file (B016). The first spike's claim that `ref()` cannot sit inside a shape was wrong and is corrected in the doc.
6. **The workbench trial** (`25d7387` harness, `c08b17e` records and findings): four blind legs, all clean on the first build, no massage, difficulty 1 or 2. From the legs: `kit/compose/README.md` now lists the generated views' names; issues `5ThcpK` and `nKloJ9`.

## Decisions made by the integrator

- **Withdrawn:** refusing a Control with both an Event input and `to`. It contradicted the controls draft; the agent caught it before anything was built.
- **Pause and the lock under none hold nothing** (item 2 above). Passed over: holding inputs until resume.
- **The status label under none is `after N inputs`**, not the agent's "N inputs so far", which is false after a scrub.
- **The trial ran as ruled although the one-file form made the two surfaces nearly the same text.** Passed over: stopping to ask whether it could still discriminate. It could not (a ceiling), which the findings say.
- **The fuzzer says "its part declares no view"** for a Control of a view-less part, where the record's table has no entry.

## Review

- **Reviewed** (independently): `9e35c53` (`y0oBwd`, labeled), `e7dd98a`'s W009 (found unsound, since replaced).
- **Unreviewed beyond the integrator's read of the squash diff:**
  - `15c2e8a`, the W009 fix: about 1,250 lines across kit/view, kit/page and kit/page/host, fail-closed, with carved-out judges in `control()` and the element events. `review.md` asks for a fresh verifier; this is the first thing to review next session. The integrator read the host half in full and the view half's added lines, counted the fixer's case tables (27 disagreements before, 0 after) and did not rerun them.
  - `544482e` (`3epoOL`) and `5aa7dde` (`XOeVvW`): small, read in full.
  - `scripts/workbench-trial` and the one-file spike: a harness and a record, exempt until built on.
- **Never checked in a browser by anyone**, added to last session's list: W009's input-state model (a range's steps, `maxlength`, a number input's typed values), the status line under clock none, a view's events under clock none.

## Prerelease

`npm run test:prerelease` at `d07bfbe` (the W009 fix and everything before it): 21 tests, 21 pass, 63 s (41 s last session; not investigated, and the W009 fixer measured `view-fuzz.prerelease.js` alone at 54 s with no baseline). The planted-fault counts were not re-read. The fast suite is 3,894 tests in about 20 s.

## Open

- Issues new this session and open: `5ThcpK` (a part-local Control's starting value: which does the page show; not reproduced), `nKloJ9` (docs: Event inputs' requiredness; a package's generated reference omits views and Controls). From before: `2tLQkY`, `6xjOAn`, `t94JA6`, `0S6qIS`, `TWsc2F`, `aQrHpd`, `85Nckm`, `Ss0skm`, `6GxilM`, `9PZnsI`, `APhChl`, `WzYBi5` (`job ls --issues`).
- Left by the W009 fix: a param's value is judged by a mirror in `session.js` (`paramProblem`) because the run's check lives in `kit/run/scheduler.js`'s `paramMisfit`; its N010 branch has no test; a range input of more than 512 steps is sampled.
- Recorded on `3epoOL` and not fixed: `session.viewEvent` refuses a `wb-control` of a part with no view (its `wb-param`, `wb-edit` and `wb-grip` are taken); a preset composes with no `.clock`; a Control named `__proto__` in `view-controls.js`.
- Ruled last session and still not built: `Ss0skm` (the shell refuses `<script>`), `0S6qIS` (a drag holds while its site stands), `TWsc2F`.
- `job orient` points at `wCaxl0` (the CPU tier decision, on hold by Ben's ruling).
- Kept probes under `local/` (gitignored): `w009-probes` (the reviewer's cases, and the fixer's tables in `after-fix/`). The contracts reviewer's `ctr-*` probes were in the session scratchpad and may be gone.
- A Trap was hit and its date updated: a copied `kit/` under `local/` is globbed by `npm test`.

## Next

1. **A fresh verifier on `15c2e8a`**, given the code and the reviewer's case files, not this summary.
2. **Ben's answers to the direction note's three questions.** If the fork goes ahead: correct the trial findings' recommendation in place, record the ruling in the spike doc, and plan stages 1 to 3 of the note (the five general API gaps; Programs and handles as values with two clients; the workbench Dialect in the kit after the deletion).
3. **The host inventory** (the note's stage 4): what `kit/page/host` decides that is in neither the composed record nor a package. It needs no ruling and can start at once.
4. **The deletion plan**, filed under a new parent.
5. `5ThcpK` (write the probe first), then the three ruled-and-unbuilt issues.
