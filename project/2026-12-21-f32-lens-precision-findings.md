# `f32` is accurate enough to trace light through the Sonnar on the GPU, in the lens's own frame

Leaf `YT6JyQ`, 2026-12-21, M5 Pro. The question: the ladder's rung 5 photographs a scene through a Sonnar in an `f32` `gpu` function, and [check 5.6](2026-12-16-ambition-ladder-test-design.md) allows at most **1 µm** of transverse difference at the film against `f64`.

## The answer

**Yes, with about 14 times to spare, and with no special numerics.** The textbook quadratic about the sphere's center, with no stable root form, no vertex-relative positions and no renormalizing, is at most **0.069 µm** from `f64` over every run in the lens's own frame (interpreter), and **0.065 µm** on the M5 Pro's GPU. The f/2 diffraction limit (Airy radius at 587.6 nm) is **1.43 µm**, 20 times the worst error. No fix is needed, so none was measured in that frame.

**The one condition is the frame.** Rung 5 must trace the lens with coordinates near the lens. With the lens 5,000 mm from the origin the worst error is **1.39 µm** and the check fails; no quadratic form or renormalizing helps.

## Setup

[`scripts/lens-precision/`](../scripts/lens-precision/README.md) says what is measured. In short: 10,000 rays that reach the image per wavelength and field (23,000 to 46,000 started), filling every clear aperture (widest beam on axis f/1.945, EFL 98.339 mm), one image plane at the 587.6 nm paraxial focus. Rays and surface numbers are rounded once from `f64`.

## Error at the image plane

`node scripts/lens-precision/run.js` (about 5 s). Micrometers.

| nm | field deg | median | 99th pct | worst | RMS spot `f64` | RMS spot `f32` |
|---|---|---|---|---|---|---|
| 486.1 | 0 | 0.0043 | 0.020 | 0.036 | 158.383 | 158.387 |
| 486.1 | 5 | 0.0049 | 0.022 | 0.038 | 152.558 | 152.562 |
| 486.1 | 10 | 0.0065 | 0.025 | 0.048 | 127.953 | 127.957 |
| 486.1 | 20 | 0.011 | 0.038 | 0.065 | 130.475 | 130.476 |
| 587.6 | 0 | 0.0033 | 0.017 | 0.028 | 136.205 | 136.205 |
| 587.6 | 5 | 0.0041 | 0.018 | 0.029 | 129.996 | 129.995 |
| 587.6 | 10 | 0.0055 | 0.020 | 0.034 | 105.516 | 105.517 |
| 587.6 | 20 | 0.0089 | 0.032 | 0.056 | 130.492 | 130.491 |
| 656.3 | 0 | 0.0035 | 0.018 | 0.030 | 115.203 | 115.205 |
| 656.3 | 5 | 0.0041 | 0.018 | 0.028 | 108.878 | 108.878 |
| 656.3 | 10 | 0.0056 | 0.021 | 0.037 | 85.722 | 85.724 |
| 656.3 | 20 | 0.0098 | 0.035 | 0.054 | 127.356 | 127.357 |

- **The worst is stable.** With 100,000 rays per fan (`--arrived 100000`, 70 s) it is 0.066 at most; with seeds 1, 2, 3 (`--seed <n>`) 0.069 at most. The 99th percentile does not move.
- **No ray changed sides.** `f32` and `f64` bring the same rays to the image (none lost, none gained). In the 100,000-ray run, 2 rays of 463,345 (486.1 nm, 20 deg) were stopped by both but for a different reason or at a different surface.
- The RMS spots are about 100 µm because the whole aperture is open at the paraxial focus (the lens's own aberration, not an error of the trace).

**Controls.** On axis the Bench `f64` trace equals `lens-oracle.js`'s `realRay` exactly (difference 0; the same formulation). The oracle takes only rays parallel to the axis, so off axis the control is a second `f64` formulation in Bench (from the vertex, stable root), which differs by at most 1.6e-10 µm: the `f64` floor. The JavaScript emulation used below agrees with the interpreter's `f32` bit for bit.

## Where the error enters

`node scripts/lens-precision/attribute.js --field 20` (and `--field 0`, `--nm 486.1`): one group of expressions at one surface in `f32`, the rest in `f64`. RMS µm at 587.6 nm, 20 deg, 2,000 rays.

| Group (at every surface) | only this group in `f32` | everything but this group in `f32` |
|---|---|---|
| the refraction (`k`, `mu cos - sqrt(k)`, the new direction) | **0.012** | 0.0065 |
| the discriminant (`b`, `c`, `b*b - c`) | 0.0045 | 0.012 |
| the root (`sqrt`, `-b ∓ q`) | 0.0039 | 0.012 |
| the normal | 0.0037 | 0.013 |
| the hit point (`p + d t`) | 0.0026 | 0.012 |
| the transfer to the image | 0.0023 | 0.012 |
| rounding the ray and surface numbers | 0.0014 | 0.012 |
| **all** | **0.012** (worst 0.051) | |

- **The refraction is the largest source**, and the only one whose removal matters: it is the rounding of the new direction, carried over up to 100 mm to the image.
- **No surface dominates.** With one whole surface in `f32`, surfaces 1 to 6 and 8 to 10 each give 0.0038 to 0.0058 µm; the flat stop gives 0.0011.
- **The quadratic's cancellation shows where the radius is large**, as expected: the discriminant and root are largest at surface 5 (r = -300 mm: 0.0034 and 0.0018 µm) and surface 10 (r = -152.64 mm: 0.0037 and 0.0031). Both are far under the figure.
- **Grazing and steep rays do not occur among rays this lens passes**: the largest angle of incidence of a ray that arrives is 49 deg (surface 9). Rays near the critical angle exist only among those stopped (the fans above hold totally reflected rays), and `f32` agreed with `f64` on their fate apart from the 2 noted.

## Conditions

**The lens's frame** (`run.js --offset <mm>`, all 12 fans; worst µm):

| Lens's distance from the origin | median (max) | 99th (max) | worst |
|---|---|---|---|
| 0 | 0.011 | 0.038 | 0.065 |
| 1,000 mm | 0.049 | 0.16 | 0.25 |
| 5,000 mm | 0.28 | 0.94 | **1.39** |

At 5,000 mm one `f32` step is 0.49 µm, and the hit point is stored in it at every surface. The fixes, each at `--offset 5000` (worst µm): `--form center-stable` 1.38, `--form vertex` 1.43, `--form vertex-stable` 1.39, `--renorm` 1.38, `--form vertex-stable --renorm` 1.43. **None helps; the only fix is to trace in the lens's frame** (subtract the lens's position from the ray before the trace).

**The index computed in the shader** (`run.js --glass32`: Sellmeier in `f32` from the coefficients, instead of the `f64` index rounded once): worst 0.059 µm. Either way will do.

## On the GPU

`node scripts/lens-precision/gpu.js` (sandbox off, about 30 s). Renderer `Apple GPU` through WebKit (sleepy), 128×128, one ray a pixel, 2,800 to 5,400 rays arriving per fan, 12 fans.

| Difference | worst over the 12 fans, µm |
|---|---|
| GPU against `f64` | 0.065 (median at most 0.0098, 99th at most 0.035) |
| interpreter `f32` against `f64`, same rays | 0.056 |
| GPU against interpreter `f32` | 0.073 |

Every pixel had the same fate (arrived or stopped, and why) on the GPU as in the interpreter. The GPU is not bit-exact with the interpreter, and does not need to be: it is as close to `f64` as the reference is.

## Predictions, written before each probe

| Probe | Predicted | Found |
|---|---|---|
| first fan | median ≤ 0.02, 99th ≤ 0.05, worst ≤ 0.3 µm; the textbook form is fine | holds |
| attribution | the refraction dominates, then the hit point; the quadratic small | refraction yes; the discriminant and root came out above the hit point |
| offset 5,000 mm | fails 1 µm (1 to 3 µm), and no form of the quadratic helps | holds |
| index in `f32` | worst ≤ 0.1 µm | holds |
| GPU | none written | |

## Not measured

- **A trace from the sensor toward the scene**, which is how Lens Bench draws and rung 5 probably will. Check 5.6 as written (difference at the film) was measured in the forward direction.
- **Other lenses.** The quadratic's rounding grows with a surface's radius; a nearly flat surface (radius in meters) was not tried. `attribute.js` would show it.
- **The M1's GPU**, and any engine but WebKit.
