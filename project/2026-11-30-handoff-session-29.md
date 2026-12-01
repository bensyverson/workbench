# Handoff: scrubbing keeps history, a release outside cancels, and a thin slice is next

*2026-11-30, session 29 (main thread; every implementer and reviewer Sonnet, at Ben's word; blind legs Sonnet and Haiku). Picks up after [session 28's handoff](2026-11-30-handoff-session-28.md). This session's commits are `58f157f..` through this file's last change.*

> **Added after the handoff was first written.** Ben tried `examples/drag` in Safari 27.2: scrubbing both ways, branching and release-outside work; **Resume did nothing**. Cause: the panels rewrote the button's label every frame, and Safari drops a click whose text node is replaced mid-press (fixed, with `setText`; older than this session; Ben has not yet confirmed the fix). Left from the same sitting: a drag made while paused does not show until time moves (`pgJWoG`'s first note), and tile sweep buttons likely have the same click bug (`4Yp7oV`). `local/resume-debug.html` is a temporary probe page to delete.

## Next

**Plan the thin end-to-end slice** (`unnhEa` ▸ `RgNlZ4`). Ben parked the default environment (`1TmpOf`, [backlog](backlog.md)) to target it. As the integrator proposed it: in a Claude artifact, a person asks for something, an agent writes a workbench Program from two or three packages, and it runs and can be edited; no book. Ben answered "Yes, we can park 1TmpOf for now, and target the thin slice next"; they did not answer the book question separately. Plan before building: what the artifact platform allows is the first thing to probe.

## What landed

- **Scrubbing keeps history** (`73cc0b4`, then `f51ed24`, `29459aa`, `fc18e53`): `rewind(t, { keepLater: true })`, `run.later`, `run.dropLater`, `run.takes`, `run.addLater`. Reviewed twice.
- **A release outside a view cancels the drag** (`04d2c34`, `4d1a900`). Reviewed.
- **In-place Apply lists the new text's diagnostics** (`896e5c0`). Read by the integrator only.
- **Blind legs on the tool package** ([findings](2026-11-30-tool-dogfood-findings.md)): both wrote the named import and a working tool.
- **Three view bugs** (`efab1fb`): label words sending twice, a label inside a drag handle, a slider whose release is lost.

## For Ben's eyes

- **Try `examples/drag` with a real mouse in Safari:** scrub back and forward; release a drag outside. `node scripts/serve/serve.js 8765`, then `/kit/page/host/?workbench=/examples/drag/workbench.js`. Every browser check this session was synthetic events or headless WebKit; Chrome, Firefox and touch are untried.
- **Calls made without you, each open to overruling:**

| Call | Passed over | When that would be right |
|---|---|---|
| Rebuilds are not part of the kept history: the text in force wins, so scrubbing forward over an old edit shows the current text | the host marks which rebuilds to keep | if a replayed cancelled drag must hash the same |
| A Grip clicked without moving writes nothing back, scrubbed or not | skip the write only while history is kept | if a click should rewrite the literal |
| Only slider-moving keys stay with the scrubber; other range inputs still pass keys to the run | every range input keeps its keys | if keyboard use of sliders matters more than game keys |
| "Outside" is the view element's own box | the stack's or cell's box (`vIWE0W`, the integrator now recommends it) | after trying it by hand |
| A cancelled slider sends its old value as a preview, no commit | a cancel phase on bound inputs | if a Program must hear the cancel |
| A bound checkbox's words inside a `wb-control` send only the checkbox's change | send both | if words should select the row and tick the box |

## Open, filed this session

- History: `a0NfC9` (restore and clock-none blur can play held inputs; unchanged edits discard), `T5NWVB` (a discard can leave a note held), `MpA3eC` (gamepad or MIDI chatter discards), `AsQChD` (a record before the first instant does not replay; older).
- Drag: `vIWE0W`.
- Tools: `GjFLHa` (a tool cannot tell what `reveal` can show; a contract change, dogfood it), `8GGOTO`, `z4hUWb`.
- Left in code: `diagnosticsAfter`'s render-check filter, kept only for three kit/page tests that hand it a made-up load (`896e5c0`).

## Review

**Unreviewed: `efab1fb`** (three view fixes: `press.js`, `land.js`, both shells) and `896e5c0` (`kit/core`). Review them first.

## Suite

`npm run test:prerelease` 46 pass of 46, 138 s, at `efab1fb`. `npm test` 5,031 tests, 0 fail, at that commit's hook, 42 s against a 30 s budget; the same day it took 22 s to 80 s. Load average was 17 to 24 at the end, with another project's `clippy` builds running, so it has not been timed on a quiet machine.
