# Handoff: session 37 (2026-12-03)

Start with `job orient`, then this doc. Current only if nothing is committed after the commit that adds this file. Ben: **Sonnet for implementation and review**; no Opus agents.

## Do first

1. **Review the unreviewed work**: `git log` commits "Fixes shared Controls captured by automatic ones…", "Keeps two blind compositions as gallery showcases", "Lets wb run set params and edit arguments" and "Puts package views on light paper and shows every source file in the Editor". One Sonnet reviewer per surface (workbench language, `kit/wb`, page).
2. **Republish the gallery and survey artifacts.** They were republished mid-session (gallery `1796332272-aaa9`, survey `1796332317-18cb`) and lack the dark-mode paper, the source viewer and `wb` params. The gallery build is now 490 files (test limit 500, platform 511). It also still serves one orphan, `gallery/fm-synth/workbench.js`.

## What landed (all on `main`)

- **Scrub bugs fixed** (`T82LE8`, `TBPtff`, `gN3bUw`): a scrub drops writes not yet in force and takes out unwritten previews; a failed Apply keeps the draft. A review found and fixed two more HIGH ones; a fresh verifier confirmed the new refusal.
- **Auto-wiring** ([design](2026-12-03-auto-wiring-draft.md), option A, Ben): an unfed Control input plays its part's own Control; `.hide`; S129, S130; S120 retired. Reviewed; the follow-up fixes are not.
- **Compositions** ([findings](2026-12-03-composing-rung-packages-findings.md)): `examples/gallery/designed-camera` and `grotesk-page`. Both needed only one output on the producer.
- **`wb run --input`** sets `<part>.param.<name>` and `<part>.arg.<address>`.
- **Dark mode:** package `render` views sit on light paper in both themes. `scripts/theme-contrast` counts what is left (29, all believed to be the tool misreading framed SVG labels).
- **Editor** lists every loaded package's files, read only.

## Prerelease

`npm run test:prerelease` at wrap-up, on `main`: 63 of 63 pass (78 s). The fast suite is 5,951 tests, about 32 s: over its 30 s budget.

## What needs Ben's eyes

Dev server on 8765, `http://localhost:8765/kit/page/host/?workbench=/examples/gallery/<name>/workbench.js` for `designed-camera`, `grotesk-page`, `sequencer-studio`, `lens-bench`. Check in dark mode, and the Editor's file picker. Nobody has dragged anything in a browser. The published artifacts were never opened on claude.ai.

## Open, in order

- **Editing package files**: design with the fork work (`iaw7uQ`). Ben after the handoff: edits to packages the user created are not forks, and edits must not stack into fork chains; ruled the proposal in the notes on `iaw7uQ`; next is its design doc.
- Rung 8, spectral path tracer: needs Ben's call, WebGL2 or WebGPU.
- Timeline stage 2; with it `VrH6J1` (branching from a mid-drag moment keeps the preview: recommended, withdraw it).
- Params in package tests (`{ T, param, value }` recommended).
- `yPBVfk`: trial checkers assume hand-written page wires; fix before the next trial.
- Composition friction left in the findings table: Control bounds lost on a fed wire, H005 on a missing `page` import, S201's wording.

## Decisions made without Ben (options passed over)

| Call | Passed over | When that would be right |
|---|---|---|
| Views on light paper in dark mode | views follow the theme through variables | if dark views matter more than every old view being readable |
| Source viewer read only, a `<select>` | editable files; a file tree | after the fork design; if browsing becomes a main activity |
| A view's send to a hidden or fed Control is dropped silently | a warning | if authors lose track of what they hid |
| `page.out.<c>` into another input stays the shared Control | an error that asks | if the shared-plus-own pair confuses |
| A scrub drops every pending write | let writes land at the scrubbed moment | never, as the timeline stands |

Stopped on "not every API update needs a blind test" (Ben, mid-session): new work is tested by the next rungs.

## Traps and cautions

- A Bash call that starts with `cat > file` and no heredoc waits on stdin until it times out.
- Fourteen stale `.claude/worktrees` folders from earlier sessions remain.
