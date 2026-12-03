# Handoff: session 36 (2026-12-02)

Start with `job orient`, then this doc. Current only if nothing is committed after the commit that adds this file. Sonnet implementers and reviewers all session (Haiku in blind batches); no Opus agents.

## Do first

1. **Fix `T82LE8` (HIGH), deciding `TBPtff` with it.** A release still building when a scrub crosses a text edit is dropped silently and its preview stays in force, so the page shows a value the text does not hold. Recommended: a scrub first takes out pending releases' previews and says so. Then `gN3bUw` (a failed Apply overwrites the draft). Probes: [the review's](2026-12-02-timeline-review-probes.js.txt).
2. **Republish both artifacts** (`A9jSbi`). Not done this session: the HIGH bug is unfixed and listing 486 files was past the context line. Until then the published gallery (v6) and survey (v10) have none of this session's work. Publishing tool note: `publish_files` showed no `contentType` field; the build now declares `text/plain` for `.peg`, and the six `.peg` files already live at that type, so a patch publish that leaves them out is safe.

## What landed (all on `main`)

- **The timeline holds the Program** (Ben's ruling; [design](2026-12-02-timeline-holds-the-program-design.md), `c40a2522`): scrubbing shows that moment's text, values and undo history; replaces the 2026-11-27 rewind ruling. Reviewed independently; run and replay held under random walks. Stage 2 (branches, so an edit from the past destroys nothing) is next. Stage 3 (structural edits stay on the timeline, `kokio4`) Ben would like, not necessary.
- **A part can take its own copy of a shared Control** (`100630b`): `page.out["<part>.<control>"]`.
- **`wb run --input`** and the gallery's `.peg` type (`db33f3a`). `FrA20O` keeps one criterion: the published playground loads.
- **Docs:** when to declare an input family; a package reference now lists views and Controls (`738d9ba`); a step reads live params from `ctx.params` (`ac25d26`).
- **Composition:** [derive on a wire](2026-12-02-derive-on-a-wire-findings.md) was dogfooded and should not be built. A [stock glue package](../examples/gallery/glue/) written with today's kit works; its limit is types.
- **Pressure ladder rungs 4, 5, 7** ([findings](2026-12-02-rungs-4-5-7-findings.md)): three new workbenches in `examples/gallery`, not in `gallery.json` (the 511-file limit).
- Review of session 35's kit changes: nothing serious (`7aa8434`).

## After the handoff

Ben found the virtual camera taking no input: the page starts locked and **Click to start** was a small button lost in a panel. It now covers the layout (test `kit/page/host/test/start-lock.test.js`). Buttons were checked in a headless browser after the click; sliders and drags were not. Open question: whether a page whose keys are optional should start locked at all, since it also starts paused.

**Ben, after the handoff: auto-wiring.** Asked whether so many `.wire(page.out…)` lines are needed; leans to **A: auto-wire page Controls in a workbench file, one copy per part**, with a wire only to share, to feed from another part, or to hide. Filed under `q7rHHO` with the open questions (keys, existing files). Design first; do it after `T82LE8`.

## Prerelease

`npm run test:prerelease` at wrap-up, on `main` after the review's fix: 61 of 61 pass (72 s).

The fast suite ran 24 to 41 s today (5,819 tests); it went over its 30 s budget while agents were running.

## What needs Ben's eyes

1. Grotesk with the new timeline, locally: http://localhost:8765/kit/page/host/?workbench=/examples/gallery/grotesk/workbench.js (about 10 s to start; a dev server was already running on 8765). Drag handle labels crowd each other at 1400 px wide.
2. The three rung workbenches, same server: `?workbench=/examples/gallery/{page-layout,virtual-camera,sequencer-studio}/workbench.js`. All four pages load in a headless browser; nobody has interacted with them.
3. Whether the kit should ship a stock glue package, and its name.

## Open, in order

- Timeline stage 2.
- Compose the rung packages for uses their authors did not plan (`pfhLiH`).
- Blind legs on the glue package (T2, T3) before value output families or record-determined seams.
- Rung gaps by count: a click sends no position; a record Control's address differs between `--input` and `.wire`; D029 for a Dialect with no lambdas; no headless picture of a `render` view; a check warning when a runtime reads `record.params.*.value`.
- `nKloJ9`: the reference still omits how a Program is written. `VBVcUa` (Grotesk scrub) is answered by the timeline and wants a browser check before closing; `grotesk/panel.js` line 2's comment is misleading.
- Fifteen stale `.claude/worktrees` folders from earlier sessions remain (as listed in session 35's handoff).

## Decisions made without Ben (options passed over)

| Call | Passed over | When that would be right |
|---|---|---|
| Kept the scrubber's old rule and proposed saying so (withdrawn after Ben) | the timeline holds the text | it was right |
| Timeline: Undo follows the shown moment | one undo stack across the timeline | if people expect Undo to ignore the scrubber |
| Builder kept `session.textInForce`; a scrub cancelling a live drag logs a restore | delete it; a scrub never logs | if the invariant must be absolute |
| Spelled a part's own Control `page.out["<part>.<control>"]` | a new call | if the spelling reads as a reference only |
| Rungs 4 and 5 built with packages isolated, data only | rule on shared libraries and derived outputs first | if a later rung cannot pass plain data |
| Kept the glue package in the gallery folder with symlinked siblings | leave it in a worktree | if symlinks upset the gallery build |
| Did not republish the artifacts | publish with the HIGH bug in | if trying the work away from this Mac matters more |

## Traps and cautions

- **Four links went to Ben broken**: `?workbench=` needs a leading slash ([scripts/serve](../scripts/serve/README.md) ▸ Traps). Load a link before sending it.
- A squash of a worktree needs the job log committed first, or the merge refuses.
