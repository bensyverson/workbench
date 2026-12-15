# examples/gallery: the published gallery

The gallery lists eighteen Bench workbenches, each its own artifact, behind one index page (Ben's trim, 2026-12-08; `chip8`, `csv-explorer`, `habit-tracker` and `photo-filter` are the stage 2 dogfood's best legs, `reaction-diffusion` is stage 1's). **The published index still shows the first five:** the other twelve artifacts are private or not yet published until their owner shares them. `gallery.json` is the manifest: `{name, title, about, path, artifact}`, where `path` is the Bench file `wb bundle` takes and `artifact` is the URL of that entry's published page. `shots/<name>.png` is each entry's headless screenshot (1600x1000, `sleepy shot`, console clean).

| Entry | Source | Shows |
|---|---|---|
| `lens-bench` | [`examples/lens-bench/`](../lens-bench/) | The full Lens Bench: cross-section with draggable surfaces, ray fans, spots, MTF, aberrations, glass catalog, optimizer. Its five starting lenses are the Run pane's presets, not separate entries |
| `data-desk` | [`examples/data-desk/`](../data-desk/) | The founding data workbench: CSV files cleaned, joined, grouped and charted, click to filter, a draggable cut that writes the Program |
| `fields` | [`examples/fields-live/fields.bench`](../fields-live/fields.bench) | A GPU surface: the swirl remap, params as uniforms |
| `fm-synth` | [`examples/fm-synth/`](../fm-synth/) | Operators, cables, envelopes, keys, live sound (click once to start it) |
| `playground` | [`examples/playground/`](../playground/) | Six starter languages, grammar, tree, source map, stack code |
| `epidemic` | [`examples/epidemic/`](../epidemic/) | The non-game entry: an SIR model an AI built from the published release (the E2E release trial's Sonnet leg, [findings](../../project/2026-12-08-e2e-release-trial-findings.md)) |
| `csv-explorer` | [`examples/csv-explorer/`](../csv-explorer/) | A person's own CSV file: table, sort, filter, column figures |
| `habit-tracker` | [`examples/habit-tracker/`](../habit-tracker/) | Today from the clock and a list kept between visits |
| `chip8` | [`examples/chip8/`](../chip8/) | A game: a CHIP-8 machine that runs a ROM the person picks |
| `reaction-diffusion` | [`examples/reaction-diffusion/`](../reaction-diffusion/) | Gray-Scott chemistry on 65,536 cells: paint seeds, move the rates, pick a named pattern (the stage 1 dogfood's Sonnet leg, rewritten, [findings](../../project/2026-12-10-stage-1-dogfood-findings.md)) |
| `photo-filter` | [`examples/photo-filter/`](../photo-filter/) | A person's own picture: brightness, contrast, blur and gray beside the original, saved at full size in slices across steps (the stage 1 and 2 photo dogfood's Sonnet leg, rerun on the host `Decode`, [findings](../../project/2026-12-11-photo-rerun-findings.md)). The artifact URL is empty until it is published |
| `grotesk` | [`examples/grotesk/`](../grotesk/) | A parametric sans: nineteen numbers draw 70 glyphs, dragged on the typed text, with kerning, metrics, ten faces and a `.glyphs` export. Spec: [`grotesk/COMPLETE.md`](grotesk/COMPLETE.md). |
| `page-layout` | [`examples/page-layout/`](../page-layout/) | A typesetter: type in a box, pick a face (serif, sans, typewriter), and the words break into lines and pages from the face's published widths; drag the measure and height on the page. Spec: [`page-layout/COMPLETE.md`](page-layout/COMPLETE.md). |
| `sequencer-studio` | [`examples/sequencer-studio/`](../sequencer-studio/) | Two rooms of bouncing shapes play notes where they strike, a piano roll writes them down and a small synth plays them: launch, remove and tune shapes, snap the roll to a scale. Spec: [`sequencer-studio/COMPLETE.md`](sequencer-studio/COMPLETE.md). |
| `survey` | [`examples/survey/`](../survey/) | Three packages as one picture: a rover you drive over a ground of samples, a tally in the corner (the earlier JS survey) |
| `virtual-camera` | [`examples/virtual-camera/`](../virtual-camera/) | A lens you turn and a scene photographed through it, computed in Bench at 128 by 96: tap to focus, drag the shapes on the top view. Spec: [`virtual-camera/COMPLETE.md`](virtual-camera/COMPLETE.md) |
| `dmg` | [`examples/dmg/`](../dmg/) | A handheld console's screen (160 by 144, four shades, 40 sprites) and a game written as pictures in text and rules: whack-a-mole, with the Quick Start beside the screen and the editor ([compared with the JavaScript original](../../project/2026-12-15-dmg-book-compare.md)). `snake.bench` (Coil) is the same package's second game and has no entry of its own. The artifact URL is empty until it is published |
| `designed-camera` | [`examples/designed-camera/`](../designed-camera/) | Lens Bench's traced lens photographs the virtual camera's scene. Its two packages are links to the ones in `lens-bench` and `virtual-camera` |

## Serving it

The Rust page is one workbench per file (a bundle is about 4.5 MB, 3.5 MB of it the core), so each entry is its own artifact and the gallery's address is an index of cards that link to them: no change to `web/`. Build and publish, in this order:

```sh
for n in <name> ...; do wb bundle <path from gallery.json> --title "<title>" --out <folder>/<name>.html; done   # the pages
# publish each page as its own artifact (declare `downloads` and `sample`), put its URL in gallery.json's `artifact`
node scripts/gallery-index/build.js examples/gallery/gallery.json <index folder>   # index.html + shots/
# republish <index folder> at the gallery's artifact (https://claude.ai/artifact/Lu3sG2GkSNErB35zpQ1HZD)
```

`build.js` refuses an entry with no artifact URL or no picture. [scripts/gallery-index](../../scripts/gallery-index/README.md) has the rest.

## The JavaScript gallery (deleted)

The earlier gallery was the JS kit's page over `examples/gallery/<folder>/` (trial sketches built for the JS kit). It was deleted with the JS kit on 2026-12-09; its last commit is tagged `js-gallery-final`, and the commit before the deletion holds the folders too: `grotesk`, `grotesk-page`, `lens-bench` (the JS original), `playground`, `fm-synth`, `page-layout`, `sequencer-studio`, `virtual-camera`, `designed-camera`, `glue`, `strings-parser-sonnet-r2`, `strings-layout-sonnet`.

The `examples/gallery/<folder>/COMPLETE.md` files that remain are those workbenches' specs, kept because Rust tests cite them item by item (the Bench workbenches in `examples/` answer to them); the folders hold nothing else.

Findings behind them: [rung 1 Lens Bench](../../project/2026-12-01-rung1-lens-bench-findings.md), [rungs 2, 3 and 6](../../project/2026-12-01-rungs-2-3-6-findings.md), [rungs 4, 5 and 7](../../project/2026-12-02-rungs-4-5-7-findings.md), [composing the rung packages](../../project/2026-12-03-composing-rung-packages-findings.md).

## Traps

- **publish_files refuses a page in the session scratchpad ("only files this session is allowed to read")** → bundle the pages into the gitignored `local/` folder of the checkout and publish from there. (confirmed 2026-12-08)
