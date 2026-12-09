# FM synth, in Bench

The FM synth gallery example ([`examples/gallery/fm-synth/`](../gallery/fm-synth/), written for the JS kit) as a Bench Program the Rust page plays: sine operators that move each other's phase, per-operator ADSR envelopes, modulation cables with amounts, self-feedback, detune and fixed-Hz partials, velocity sensitivity, voices that steal the oldest, thirteen presets, a live scope, spectrum analyzer, algorithm diagram, envelope picture and phrase roll, and a `.wav` export. Findings: [project/2026-12-07-fm-synth-in-bench-findings.md](../../project/2026-12-07-fm-synth-in-bench-findings.md).

| Path | Is |
|---|---|
| `fm-synth.bench` | the Program file: thirteen patches, each a `pub let` (`epiano` first, which the page opens); the text is the patch |
| `packages/fm/` | the `fm` package: `fm.bench` (builder, hooks, `ui` block, whose `page` entry gives the Patch panel a column of its own beside the editor, the pictures and the keys' form: VIEWS.md `[ui.page]`) and sixteen modules (`types`, `pitch`, `env`, `graph`, `voice`, `phrase`, `player`, `wav`, `fft`, `scope`, `draw`, `keyboard`, `plots`, `diagram`, `envpic`, `rows`), each under 400 lines. Its `piano` view draws the `keys` Control as a keyboard (white keys, black keys over them, the computer key on each), every key `on: hold(keys, <note>)`: press one to play it, slide for a glissando, two fingers for a chord, and a key held from the screen, the computer or MIDI is drawn pressed |
| `golden.json` | the JS renderer's output for every preset, from the retired JS fm-synth-bench script |

## Play it

```sh
cargo build --release --target wasm32-unknown-unknown -p wb-wasm
cargo run -p wb-cli -- bundle examples/fm-synth/fm-synth.bench --package examples/fm-synth/packages/fm \
  --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out fm-synth.html
```

Open `fm-synth.html`, press **Space** (or click anywhere) once so the browser lets sound start, then play the keys on the Piano pane with the pointer, or Z to M and Q to I (the black keys on the row above), or a MIDI keyboard, or **Space** for the phrase. The Patch panel's sliders write their numbers back into this file's text. An operator's `fixed:` (a frequency in Hz that ignores the note) is `f64?`, left out or `none` to follow the note by its ratio; the panel's **auto** button beside its slider writes `none` over a fixed Hz, and a fixed Hz back (440) over `none`, and moving the slider while auto fixes it at that value. The page runs this Program in the interpreter, which costs roughly a third of a second of work per second of sound for each voice of four operators at 44.1 kHz (native release build, measured with `wb bench play`; wasm is slower): the status line counts underruns, and a patch with fewer `voices`, operators or a lower `sampleRate` costs less.

`cargo test -p wb-core --test it fm_synth` checks the patches, plays them and compares their export with the JS renderer's (`-- --include-ignored` adds every preset).
