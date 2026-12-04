# examples/gallery: trial sketches kept beside the examples

Vendored copies of what blind trial legs built, so the gallery artifact (`node scripts/slice-artifact/build.js <folder> --gallery`, see [scripts/slice-artifact](../../scripts/slice-artifact/README.md)) can be rebuilt after the trials' scratch folders are gone. `gallery.json` lists every composition the gallery shows, the repo's own examples and these: `{name, title, about, path, group, preset?}`.

**This is a staging area.** The long-term aim (Ben, 2026-12-01) is for `examples/` to showcase impressive use cases. These are trial products: sketches, not showcases and not oracles. They are excluded from the type check (`tsconfig.json`) and from the tests; their package files are hash-listed by their `wb-package.json`, so leave them as they are (an edit needs `node scripts/pkg/hash.js <package>`; `lensbench` and `grotesk` gained an output each on 2026-12-03, both now 0.3.0). **`lens-bench` is the exception** (2026-12-02): it was rebuilt past the trial leg to meet its own checklist, [COMPLETE.md](lens-bench/COMPLETE.md), and its folder holds that and a REPORT of what is met. It has its own gallery entry for the workbench and one for each starting lens. Each folder holds the leg's `workbench.js`, its package folder and its `REPORT.md` (the leg's own account, with its guesses and kit gaps); the transcripts, logs, docs and checkers were not kept.

Findings behind them: [rung 1 Lens Bench](../../project/2026-12-01-rung1-lens-bench-findings.md), [rungs 2, 3 and 6](../../project/2026-12-01-rungs-2-3-6-findings.md) (Grotesk, language playground, FM synth), [strings stage A](../../project/2026-12-01-strings-stage-a-findings.md) and [the strings design draft](../../project/2026-12-01-strings-design-draft.md) (the P and G tasks), [the slice platform findings](../../project/2026-12-01-slice-platform-findings.md).

## Kept

Every kept leg passes `node scripts/wb/wb.js check <workbench.js>` (0 errors) and draws in the built gallery (headless screenshot, 1600x1000, 2026-12-01). Where both models built a task, the leg that does the most was kept.

| Folder | Task, model | Why kept | What would make it a showcase |
|---|---|---|---|
| `lens-bench` | Lens Bench, built to [COMPLETE.md](lens-bench/COMPLETE.md) from the Sonnet sketch (2026-12-02) | The first demo-complete example: drag radii, gaps and apertures, step glasses, f-number, focus, object distance, sensor format; cross-section, spots, ray fans, MTF, aberrations; five starting lenses (the gallery lists each beside it); an optimizer and two exports. [REPORT](lens-bench/REPORT.md) says what is met | Typed numbers in the prescription table (the host judges each bound input by rebuilding; see the report), anomalous-dispersion glasses, adding or removing a surface |
| `grotesk` | Grotesk, built to [COMPLETE.md](grotesk/COMPLETE.md) from both trial legs (2026-12-02): Haiku's way of naming a height in a glyph call was the idea kept, Sonnet's face parameters the list kept; the two legs' folders are removed | 70 glyphs (A to Z, a to z, 0 to 9, seven marks) drawn from fifteen face-level params, so a handle on the x-height moves every letter; typed text and a specimen; single or two-storey a and g; serifs, slant, contrast, roundness, width; kerning; metrics table; .glyphs and .svg export; ten more faces, each its own gallery entry | Interpolation between two faces, a variable font, overlap removal, ? and accents, double-click editing of one glyph, and a page button for each file action (see the build's report) |
| `playground` | Language playground, Sonnet leg built out to a checklist (`COMPLETE.md`, 2026-12-02) | Six starter languages with 37 examples, editable PEG grammar and source, tree with depth and fold controls, click a node to mark its source, grammar-colored source, errors in place, five evaluators, stack code, parse statistics | Syntax highlighting inside the editor itself (a kit gap), a file-action button on the page, a CPU-tier parser |
| `fm-synth` | FM synth, Sonnet leg, then completed to the 22-item [COMPLETE.md](fm-synth/COMPLETE.md) checklist (2026-12-02) | Up to 8 operators with per-operator envelopes, detune, fixed Hz and velocity; rewirable cables; 13 presets; keyboard, on-screen and MIDI keys; waveform, spectrum, algorithm and envelope pictures; audio player and .wav download (rendered, not live); every number a slider | Live audio (a kit gap, G1), a button on the page for the declared `.wav` action (G2), and adding or removing operators from the page |
| `strings-parser-sonnet-r2` | Strings trial P (parser), round 2, Sonnet | Iterative parser, smallest working one, difficulty 2 | A syntax-tree view and error marks in the text; the scaffold's views are plain |
| `strings-layout-sonnet` | Strings trial G (word layout), Sonnet | Short and correct; difficulty 2 | A drawn line of words at their advances, not a table |
| `glue` | A probe, not a leg (2026-12-02): can a package built with today's kit hold the composer's own rule? `glue/glue` is the package; `survey/` slows the rover after a heavy sample, `compare/` subtracts two lenses' focal lengths. Their sibling packages are links. Check each with `wb check` on its `workbench.js`; not in `gallery.json` (the build is near its file cap) and no headless screenshot was taken | Shows a rule with memory and a value computed from two parts, with no kit change | Output families, ports whose seam the Program chooses, and Event outputs |

**Clocks (2026-12-04).** The timeline follows the clock source, so a workbench whose parts all step on demand and that only changes when edited declares `.clock("none")` and has no scrubber: `grotesk`, `lens-bench`, `glue/compare`, `fm-synth`, `playground` and the two strings sketches do. The package-alone presets (`grotesk-light`, `lens-bench-singlet` and the rest) have no workbench file to declare it in and still run on a display clock, with a scrubber.

## Compositions

Packages put together for a use their authors did not plan, kept from two blind builds (2026-12-03, [findings](../../project/2026-12-03-composing-rung-packages-findings.md)). Each folder holds only a `workbench.js`; its packages are links to the sibling folders. Each passes `wb check` on its `workbench.js` and was looked at in headless WebKit (1600x1000, 2026-12-03). Not in `gallery.json` (the build is near its file cap).

| Folder | What it shows | The one package edit it needed |
|---|---|---|
| `designed-camera` | A lens designed in Lens Bench photographs the virtual camera's scene: change a radius, the f-number or the object distance and the picture's blur and framing follow. Tapping the picture to focus does nothing here: the lens takes no focus request | `lensbench` publishes `camera` (focal length, f-number, object distance, sensor width) |
| `grotesk-page` | A face shaped in Grotesk sets the page-layout setter's text: widen the letters, thicken the stems or loosen the tracking and the lines break again. The page draws a stand-in font at the face's widths, not its outlines | `grotesk` publishes `metrics` (the width table) |

## Discarded

Removed from the repo (they were never published). Each also passed `wb check`.

| Leg | Why not kept |
|---|---|
| Lens Bench, Haiku (p4oZnc-haiku) | One Control (aperture) and a Performance tab; less than the Sonnet leg's two views and three Controls |
| Playground, Haiku (DxUdMy-haiku) | Tree view truncated to one row and a one-line grammar box; the Sonnet leg shows the tree, errors and result |
| FM synth, Haiku (FwL0Rt-haiku) | Waveform and spectrum without labels or a patch line; fewer Controls than the Sonnet leg |
| Strings P round 1, Sonnet and Haiku (78nz2P-p-*) | Superseded by round 2 (same scaffold, tighter task) |
| Strings P round 2, Haiku (78nz2P-p2-haiku) | Same pictures as Sonnet's; difficulty 4 of 5 and a larger lambda (11.7 KB against 8.8 KB) |
| Strings G, Haiku (78nz2P-g-haiku) | Identical output to Sonnet's; longer for no gain |

## Not in the gallery

`examples/rings.js` is a fields-dialect Field (`field("rings")...build()`) shown in the README's Quick Start. It is no workbench file and no package, so the kit page cannot open it; the README's Quick Start lowers it with `lowerField`.

Pressure-ladder rungs 4, 5 and 7 (session 36, one blind Sonnet build each, unseen in a browser, not yet in `gallery.json`): [page-layout](page-layout/), [virtual-camera](virtual-camera/), [sequencer-studio](sequencer-studio/). Findings: [rungs 4, 5 and 7](../../project/2026-12-02-rungs-4-5-7-findings.md).
