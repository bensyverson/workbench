# The timeline holds the Program

*2026-12-02, session 36. Ben: "I don't understand why it wouldn't be the case that the timeline captures 100% of the current state, including the program (storing it as a diff rather than a snapshot to save space)", and "I think structural edits could break history" and "Don't get me wrong, I would like 3, but it's not necessary" (3: structural edits that stay on the timeline). This replaces the 2026-11-27 ruling in [the controls draft](2026-11-27-controls-draft.md) that a rewind moves the run and not the text (leaf `vXxknp`). Why it came up: in Grotesk, scrubbing back kept the old sample text and showed the new width (job `VBVcUa`).*

> **Narrowed 2026-12-04 (Ben: "Yes, B seems right"):** the timeline follows the workbench's clock source. A workbench whose clock is `none` (it changes only when edited: Grotesk, Lens, a parser) has no timeline, no scrubber and no checkpoints; undo is its history. A workbench that runs in time keeps the rule below whole: scrubbing shows that moment's text, values and run state. Tools never rewind in either kind. Why: nobody decided every workbench has a time machine; it accreted (LoadHigh's web vision, the architecture synthesis's snapshots and replay, the UI survey's "generic" transport), and this design's founding bug was a scrub in Grotesk, which has no time to scrub. Determinism, the input log and replay hashes stay for every workbench: they are the oracle. See [the Bench foundations](2026-12-04-bench-language-foundations.md), call 5.

## The rule

**At any moment on the timeline, the page shows what was true then:** Program text, params, inputs and run state. The text is still the source of truth: the text as of that moment.

## What follows

| Event | What happens |
|---|---|
| A released slider, Grip or bound edit; an Apply; an action's edits; Undo, Redo | where the parts can be rebuilt in place, the edit is an entry of the run's log, stamped at T, carrying the new text (whole or as a diff: the log's business) |
| Scrub or seek back | the editor, panels, handles and params show the text and values of that moment |
| Scrub forward, Resume | the held text edits play again with the inputs, in order |
| A structural edit (one that starts a new run today: parts, wires, wire options, a written edge, the layout, the clock) | the timeline ends and a new one starts, and the page says so. Accepted for stages 1 and 2; stage 3 lifts it |
| Replay of a log | reproduces text edits, since the log carries the texts (today a build-time param input after an Apply does not replay, N005) |
| Unapplied typing in the editor | not state: it survives a scrub as a draft and is never overwritten by one |
| Selected tab, zoom, scroll, dock layout | not state of the thing built: not logged |

The host's step that puts the current text back in force after a scrub (`session.textInForce`, kit/page/host's Editor bullet) goes away.

## Stages

1. **Text edits on the timeline**, as above. An edit made while scrubbed back still discards the later history, text edits included, as inputs are discarded today.
2. **Branches:** an edit from the past keeps what it would discard, with one "return to where I was" control. No branch tree.
3. **Structural edits on the timeline** (wanted, not necessary): the run takes "the composition changed here", surviving parts keep their state and new ones start at that instant. Needs its own scheduler design. Stages 1 and 2 must not close it off: a log entry that carries a text should not assume the composition is the same.

> **Built 2026-12-04 (leaf `0KRUH2`), for the narrowing above:** the run reads the composed record's clock source. With `"none"`, `createRun` takes no checkpoint after the one at its start (`run.timeline` false; the settler's forks take their own snapshots, so judging an input and an all-or-none rebuild are untouched), `page.status().timeline` and the session snapshot say so, `session.scrub` does nothing, and the host hides the transport row and scrubber. Replay, the input log and the state hashes are unchanged (`kit/run/test/no-timeline.test.js`, `kit/page/host/test/no-timeline.test.js`). The "Undo follows the timeline" decision below holds only where there is a timeline; in a clock-`none` workbench undo is the text's plain undo. The package-alone presets of Grotesk and Lens Bench have no workbench file to declare a clock in and still run on a display clock with a scrubber; giving a preset of an all-demand package clock `none` is open (`presetOf` has no clock).

## Decided here (the builder may push back with a reason)

- **Undo follows the timeline.** The undo steps at T are the text edits at or before T; an undo is itself a new edit at T, so it discards the later history like any other.
- **A draft made on one moment's text and still unapplied after a scrub** is rebased where the changes do not meet, and otherwise kept with a note that the text under it changed (what a write under a draft already does, `rebaseDraft`).
- **An edit that cannot be rebuilt in place** (kit/run's `rebuildNow` fails and the host starts a new run) is treated as structural.

## Serves

Grotesk (a non-game: face params and kern calls), the survey (params a runtime reads while running) and Lens Bench (no clock: each edit is its own instant).

## Stage 1 as built

*2026-12-02, leaf `3FuViC`.* How it works is in [kit/run](../kit/run/README.md) ("Text edits on the timeline"), [kit/core](../kit/core/README.md) and [the page](../kit/page/host/README.md) (Editor). Readings of this design that the build had to choose:

- **An entry** is a `rebuild` input that carries the text whole, one for each part, all at one stamp (`run.rebuildNow` changed to log them so). It names no composition, which leaves stage 3 free to add one.
- **The later history holds every rebuild**, previews too, since a tick run's state depends on them. A moment in the middle of a drag therefore shows the drag's preview over the text it was dragged on; a Grip there writes that text.
- **A scrub during a live Grip drag cancels the drag first**, through the log, so no preview of a drag that will never be released stays in force.

  > **Corrected 2026-12-03** (leaves `T82LE8`, `gN3bUw`): this said the cancel is the one thing a scrub can log. A scrub also takes out every other preview no write has taken ("Writes and a scrub", below).
- **`session.textInForce()` stays** as the question "is a preview that no release wrote in force", which an Apply of the unchanged text still answers by putting the text back. The step this design retires, the one after a scrub or a seek, is gone.
- **A write waiting for its build when the timeline moves to another text keeps nothing.**

  > **Corrected 2026-12-03** (leaves `T82LE8`, `TBPtff`): too narrow. It left the preview of a dropped release in force with nothing listed, and let a write that crossed no text edit land at the scrubbed moment and discard the history after it. "Writes and a scrub" below replaces it.
- **An outside replay** of a log with text edits needs each text built first (kit/core's `replayBuild`).
- **The report this fixes** (job `VBVcUa`): in Grotesk, scrubbing back kept the old sample text and showed the new width.

## Writes and a scrub

*2026-12-03, leaves `T82LE8`, `TBPtff`, `gN3bUw`.* Tests: `kit/core/test/scrub-writes.test.js`.

- **A scrub (or a seek) makes every write asked for before it and not yet in force stale**, whether or not it crosses a text edit: a release, an action's edits, an Apply, an Undo, a Redo. A Resume that plays the timeline to another text does the same. A write asked for afterward is an edit at the moment shown, as any other.
- **The scrub first takes out the previews no write has taken**, at the moment it leaves and through the log: live Grip drags, pending releases, and held `wb-edit` and `wb-param` previews that were never released. An argument's preview gives way to the text's record; a param goes back to the value it had before its first preview, which need not be the text's (a param field may have set it). A release that had already landed is not touched, nor is a param an edit of the text has since declared at the previewed value (the run no longer holds it as set). Afterward the records, the text and `textInForce()` agree.
- **The in-page agent's writes are asked for when its code calls them**, so one still in the agent's own build, or queued behind another, is dropped and listed like one the Core holds.
- **A dropped write is never silent:** an H012 warning under `editor` names it.
- **A scrub to the top** lands on the top as it is once the previews are out, so it does not show the preview it just removed. The moments between keep what was on screen at them, previews included.
- **An Apply that does not build keeps the person's draft** in the editor and lists the refusal; only a write that succeeded puts the text in the draft's place.

Passed over: letting a waiting write that crosses no text edit land where it was asked (it would need the run to take an entry in the middle of its history, which is stage 2's ground); waiting for the build before moving (a scrub would stall on it); restoring a param to the text's declared value (it would undo a value set by hand).
