# lens-precision: is `f32` accurate enough to trace a camera lens?

It traces one fan of rays through the Sonnar of the ladder's lens task (read from [`guide-trial`](../guide-trial/README.md)'s `tasks/lens.files` and `ladder/lens-oracle.js`, not copied) in `f64` and in `f32`, at 486.1, 587.6 and 656.3 nm and at 0, 5, 10 and 20 degrees, and reports the transverse difference at the image plane. The answer and every figure are in [the findings](../../project/2026-12-21-f32-lens-precision-findings.md).

```sh
node scripts/lens-precision/run.js                        # the table: interpreter f32 against f64, about 5 s
node scripts/lens-precision/run.js --offset 5000          # the lens 5 m from the origin of its coordinates
node scripts/lens-precision/run.js --help                 # --form, --renorm, --glass32, --arrived, --seed, --json
node scripts/lens-precision/attribute.js --field 20       # which surface and which expression the error enters by
node scripts/lens-precision/gpu.js                        # the same trace on this machine's GPU; sleepy, sandbox off, about 30 s
```

All use `target/debug/wb` (or `$WB`); no build beyond that.

## What is measured

- **The fan.** Rays with direction (0, sin field, cos field) start on a disk of radius 39 mm at z = -10, uniform in area, from the ladder's Park-Miller stream. The disk covers the first surface's clear aperture, so every ray the lens can pass is in it: wider than f/2. A fan ends when `--arrived` rays (10,000) have reached the image in `f64`.
- **The image plane** is the paraxial focus at 587.6 nm, one sensor for all wavelengths.
- **`f32`** is `trace32` in [`lens.bench`](lens.bench), in the lens's own frame (z from the first vertex), evaluated by the interpreter: each ray and each surface number is rounded once from `f64`. `--form center` (the default) is the textbook quadratic about the sphere's center.
- **`f64`** is `trace64`. The floor column is the difference between it and a second formulation (from the vertex, stable root). On axis the oracle column is the difference from `lens-oracle.js`.
- **lost**, **gained**, **other**: rays one precision brings to the image and the other stops, and rays both stop for different reasons. They are never in the error figures.
- **`attribute.js`** runs [`emulate.js`](emulate.js), the textbook trace in JavaScript with `Math.fround` per operation, with one group of expressions at one surface in `f32`. It first holds the emulation to the interpreter bit for bit and stops if one ray differs.
- **`gpu.js`** writes a surface around `lens.bench` (one ray a pixel), takes the shader and reference from `wb gpu`, draws it with [`gpu-parity`](../gpu-parity/README.md)'s page and compares floats in micrometers.

Tests: `node --test scripts/lens-precision/test/*.test.js` (the statistics, and the emulation against the oracle).

## Traps

- **A surface's pixel centers are not where `(i + 0.5) * extent / grid` puts them in `f64`** → they are rounded `f32`; make the frame's extent and the grid powers of two when a shader derives numbers from the pixel. (confirmed 2026-12-21)
