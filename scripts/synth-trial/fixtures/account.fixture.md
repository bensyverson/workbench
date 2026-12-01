# Notes on the build (a fixture: the reference leg's account, copied into a test's leg folder under the name the checker reads; never a leg's input)

## What I built

A `synth` package: a Dialect with operators, envelopes, an algorithm of modulation edges and a phrase; a runtime that keeps the held notes in a voice list; `render.js`, which renders notes to an array in blocks of 128; a view; knobs; a `.wav` action; and `workbench.js`.

## Where the algorithm lives

In the Grammar: `.modulate({ from, to })` declares an edge, and the root check refuses a cycle (A004) and a self-loop (A003). Rewiring is a one-line edit of an example's text.

## Where rendering happens, and how it fits a workbench with no clock

Rendering is a pure function of the record and the notes, called on demand: by the view's `declared` output (a preview of the phrase's first note) and by the export action. The run holds only the voice list, so a part on a demand clock steps when a note arrives and the workbench says `.clock("none")`. No per-sample state exists, so nothing grows.

## Sine

I wrote `sin` with +, -, * and `Math.floor` only in the engine, so it rounds the same in every engine. The view uses `Math.sin` for its spectrum, which is only a picture. `Math.exp` and `Math.pow` are still the engine's own, so a replay across engines is exact only up to those.

## Live audio

Not built. An AudioWorklet would own the block clock (128 frames); the page would post note records to it straight, and the run would keep the voice list for display. The workbench's clock would be `"audio"`, which the kit refuses today.

## Where the documents misled me

Nothing in the reference's case.

## What I had to guess

Nothing in the reference's case.

## Kit gaps

The page offers no button for the export action, and a view cannot read the record, so the waveform comes through a `declared` output.

## Difficulty

Not applicable: the reference was written by the harness's builder.
