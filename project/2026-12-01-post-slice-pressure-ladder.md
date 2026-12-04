# After the slice: a pressure ladder from Ben's sketches

*2026-12-01, session 33. Inputs: [Ben's sketches](2026-11-27-workbench-sketches.md), [the 11-27 feasibility findings](2026-11-27-sketch-feasibility-findings.md), and a read-only audit by a Sonnet agent that checked the seven gaps against the code (it ran no tests; its unverified claims are listed at the end).*

## Why

The slice proved one loop: ask, an agent writes a workbench file, it runs, a person edits and undoes. Its parts (survey's rover, tally, site) are too alike to stress the kit's seams. The sketches are the real test. Order them so each rung exercises a different seam, mixing non-games and compositions.

## The 11-27 gaps today

> The findings doc is partly obsolete: on 2026-11-29 "the view is the web" was ruled and Draw was deleted, which dissolves gap 5.

| Gap | Status now |
|---|---|
| 1 Interaction | mostly done (Controls, write-back, Grips, history, devices, editor). Missing: a pointer record, adding or removing a call by write-back, a wide frame shown in part, live arguments through a rebuild, 3-D picking |
| 2 Heavy algorithms and data files | plumbing done (json, csv, text files reach the runtime; no binary); CPU tier stage 1 built but open in `job` |
| 3 Derived outputs (image, audio buffer) | **open**; still parked |
| 4 GPU image pipeline (accumulation, multi-pass, richer kernel shapes), WGSL, AudioWorklet | **open**; the GLSL emitter and its WebGL2 agreement harness exist for a single-pass uv-to-color Kernel (M2, `kit/emit/glsl`, `kit/harness`); file export as an action is built |
| 5 Draw's vocabulary | dissolved into the view. Left: a view cannot read its package's files, and there is no x/y chart |
| 6 Time past the game loop | demand-only runs done; audio master clock open |
| 7 Data across packages | partly: data seams work; Dialect imports and shared libraries not built, awaiting a ruling |

## The ladder (recommended)

| Rung | Sketch | Kind | Seam it forces | Smallest first slice |
|---|---|---|---|---|
| 1 | Lens Bench | non-game | json data file (glass catalog), demand clock, x/y chart | extend `examples/lens` to sequential surfaces, trace a ray fan, draw it in an SVG view |
| 2 | Grotesk | non-game | Grips bound to builder arguments; a view reading package files; file export | glyphs from components as SVG paths, Grips for stem and roundness, a `.glyphs` text export |
| 3 | Language playground | non-game | text Control, editor, errors, CPU tier | a calculator Dialect whose source is a text Control; the runtime parses it and shows the AST |
| 4 | Page layout ("Book") | composition (Grotesk plus text) | a font as cross-package data (gap 7), CPU tier, timeless demand parts | paginate a short text with a metrics table passed as data |
| 5 | Virtual Camera | composition (Lens Bench plus scene) | lens as data on a wire (trialed once), a derived image (gap 3 in CPU form) | scene and lens in, a small image out |
| 6 | FM synth | game-free, audio | audio blocks, runner, live-argument rebuild | render N samples to an array on demand, show a waveform, download a WAV |
| 7 | Sequencer studio | composition (synth plus physics) | nesting two copies (S101 today), cross-part Events | shapes and physics firing notes, silent |
| 8 | Spectral path tracer | GPU | image seam proven at rung 5; accumulation and multi-pass on top of the existing GLSL emitter | last; first slice a single-pass GLSL tracer, one sample per frame; WebGL2 first (Ben, 2026-12-03); declare passes and buffers so WGSL can be a second target |

Each rung runs the local ruling: fresh blind agents (Sonnet plus at least one Haiku) build the sketch from the kit's docs under a strict check, with a non-game leg at every design stage; their difficulty is feedback on the kit. Rung 8 can precede 6 if the GPU matters more than audio.

## Decisions for Ben

1. The ladder's order, above all rung 1 first (cheapest, closest to done) and the path tracer last (his earlier ruling: GPU, deferred).
2. Gap 7: allow Dialect imports and shared libraries, or keep packages isolated and pass data only. Rungs 4 and 5 force it.
3. Gap 3: rule on derived outputs (an image or audio buffer beside state) before rung 5.

> **Corrected 2026-12-01, same session, after Ben:** the audit said there was no GPU backend; the GLSL emitter is the M2 deliverable. What is missing is the pipeline around it. Not checked: whether the page shows a fields shader live today.

## Not verified by the audit

The editor's quality, whether CPU tier stage 1 runs Knuth–Plass end to end, the camera and lens trial findings, the host's download UI, whether `kit/harness/gl.js` is real, and that `checkState` still refuses typed arrays.
