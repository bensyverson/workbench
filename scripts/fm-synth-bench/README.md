# fm-synth-bench: the JS FM synth's sound, as references for the Bench port

The FM synth gallery example was rewritten in Bench ([`examples/fm-synth/`](../../examples/fm-synth/), leaf `sFzuRO`, agent fm65; findings in [project/2026-12-07-fm-synth-in-bench-findings.md](../../project/2026-12-07-fm-synth-in-bench-findings.md)). These scripts read the JS version it came from (`examples/gallery/fm-synth/fm/`, which they do not change) and are plain Node ES modules with no dependency.

| Script | Does |
|---|---|
| `presets.mjs` | Loads the 13 JS presets (`fm/examples/*.js`) as plain patch data by running each file's `fm(...)` chain against a recorder; `renderable(patch)` shapes one the way `fm/render.js` reads it. Shared by the others. |
| `convert.mjs` | Prints the Bench Programs of those presets: `node scripts/fm-synth-bench/convert.mjs` (the body of `examples/fm-synth/fm-synth.bench` after its header; epiano first). |
| `golden.mjs` | Renders every preset's phrase with the JS renderer (`fm/render.js`) and prints `examples/fm-synth/golden.json`: `node scripts/fm-synth-bench/golden.mjs > examples/fm-synth/golden.json`. Per preset: rate, bits, frame count, an FNV-1a hash of the whole integer sample stream, JS peak, rms and clipped count, the first 64 samples and every 97th. The Rust test `crates/wb-core/tests/it/fm_synth.rs` exports each preset through the Bench `wav` action and compares. |
| `chaos.mjs` | Renders each preset with every feedback raised by one part in 2^52 and prints the first frame where the output changes: `hat` (feedback 3.5) at frame 17, `lead` (2.5) at 83, `clav` (1.4) at 64, `bass` (0.7) at 22,424, `gong` and `organ` never. It is the evidence that those presets cannot match sample for sample across two `sin` implementations. |

Regenerate `golden.json` whenever `examples/gallery/fm-synth/fm/synth.js`, `env.js`, `pitch.js` or a preset changes, then rerun `cargo test -p wb-core --test it fm_synth -- --include-ignored`.

## Traps

- **The package fails `K004` or `K006` after editing a module of `examples/fm-synth/packages/fm`** → the manifest's `files` must hold the current `sha256-` of every module: run `wb package hash examples/fm-synth/packages/fm` after every edit. (confirmed 2026-12-07)
