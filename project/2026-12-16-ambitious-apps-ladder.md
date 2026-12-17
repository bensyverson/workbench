# The ambition ladder: composed DSLs from a CAD modeler to a path-traced photograph (2026-12-16)

*Ben, 2026-12-16: the founding examples are too small to trip the triggers we parked. The promise is a person saying "design me a solid-geometry CAD DSL", then "a lens design toolkit", then "show the lens in 3D with the CAD thing", then "a GPU spectral path tracer for the CAD scenes", then "photograph a scene through one of our lens designs", and the same source running in a Claude artifact, as a macOS app, and (slower) on an ESP32. Lineage: [dialect composition](2026-11-23-dialect-composition-and-extension.md) ("the path tracer and the modeler"). Status: a plan, nothing built; the rungs are blind design legs first (see [dogfooding](dogfooding.md)).*

## What exists

Lens Bench, virtual-camera and designed-camera (a lens cross-section, cameras, a scene package), the `shade` and `view` packages, fields and SDF sketches, `bench-gpu` (GLSL ES fragment shaders only), the C export with the macOS and ESP32-C3 platforms, workbench composition (C: demand parts only).

## The ladder, and what each rung should trip

| Rung | The person says | Expected to trip |
|---|---|---|
| 1 CAD | "a solid-geometry modeling DSL" (CSG and SDF solids, transforms, a mesh or distance query, a 3D view as a picture) | a package that other packages import; list `max` caps on meshes; step budgets on a CPU render; a 3D picture too big for the page's draw (the 2 MP trigger (a), Metal parked) |
| 2 Lens | "a lens design toolkit" (surfaces, glasses with dispersion, ray trace through a stack, spot diagrams) | reuse of rung 1's vectors and the Lens Bench cameras; units package; f64 on the CPU against f32 on a GPU |
| 3 Lens in 3D | "show the lens in 3D using the CAD thing" | a package composing two others' types (extension, not a merged dialect); a clocked view part in a workbench (C compositions refuse non-demand parts) |
| 4 Tracer | "a GPU-accelerated spectral path tracer for the CAD scenes" | `bench-gpu`'s limits: loops, a random-number stream, scene data past the 224 uniform rows (textures from `Bytes` needed), accumulation across frames, a GPU readback as a logged input; **the Metal trigger (b)** (an MSL emitter from the GPU LIR) for the same scene on a Mac |
| 5 Photograph | "photograph a scene through one of our lens designs" | the lens stack as the tracer's camera (rung 2 inside rung 4), spectral dispersion, progressive samples, a seed in the record |
| 6 Small iron | the same CPU tracer on an ESP32 at low resolution | memory profiles (`SSTB3o`), the step budget and wall time, no `f64` on some profiles, the CoreS3's screen |

The order has one idea in it: **write the CPU path tracer in Bench first** (rung 4's reference). It is the oracle the GPU shader is held to (the GPU parity figure is 1e-3 per component), it runs on the page (wasm), in the C and macOS export, and on the ESP32, and it makes rung 6 nearly free. The GPU version is then a second backend of one scene, not a second program.

## Open questions the legs will answer (do not decide them first)

1. Does a person's "design me a CAD DSL" produce a package the next request can import, or does each leg reinvent `vec3`? (the diamond problem)
2. How many `gpu` lowering refusals does a spectral tracer meet on its first attempt, and which are the kit's gaps (loops, buffers) rather than the leg's?
3. Does Metal arrive as an MSL emitter, or does the page's shader text suffice via `MTLLibrary` from source? (an experiment, not a design)
4. Which workbench composition rule (demand only) has to move for a progressive render?

## First move

Rung 1 as a blind design leg (Sonnet, Haiku, Qwen; the guide and the packages, nothing else; the person's one sentence), judged by what the next rung can import and by the pictures. Dogfood rule: a leg's difficulty is feedback on the kit, not on the agent.
