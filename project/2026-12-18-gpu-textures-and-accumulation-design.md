# GPU textures and accumulation: a design (2026-12-18, leaf XWLalG)

**Status: a design for Ben to rule on. Nothing is built.** Every line count is an estimate. Every other figure is measured, and names the tool that measured it (section 2).

**The answer in one paragraph.** One piece of plumbing serves all three uses: a `gpu` function reads a texture with `texelFetch`, and the page uploads the texture's bytes by a generic rule. Three writers differ above it. (a) **Pictures:** a view captures a `host.Picture` (the record that already exists, `{width, height, rgba}`), and `shade` gains `texel` and `sample`. No new Bench type is needed. (b) **Data captures:** a list capture that would pass R008 moves into an integer texture on its own. The author writes nothing, and every program that fits today stays byte-identical. (c) **Accumulation:** a surface declares `passes: <n>`. Its shader takes the pass index, and the picture is *defined* as the mean of the shader's results over passes 0 to `<n>` - 1, summed in `f32` in pass order. **The accumulation buffer is never Program state.** It is a derived output: a pure function of the shader's inputs and `<n>`. The page computes it progressively on the GPU, the interpreter computes the same definition exactly, and nothing about it is hashed or recorded, because nothing about it needs to be. The kit decides when to restart: any change to what the shader reads, which is exactly when the core already sends a new draw. A Program whose GPU picture must carry *history* (a simulation that takes input while it runs, such as reaction-diffusion) is not served, and the doc says so (section 7). Order: pictures, then data captures, then accumulation, then the ladder's rung 4c.

## 1. Where this starts

- A `gpu` function is one fragment shader per surface, with no memory between frames and no sampler. See `[gpu.surface-not]` in [VIEWS.md](../bench/VIEWS.md), and the "Not supported" line in [MODULES.md](../bench/MODULES.md), "GPU functions". A surface draws only on the page, in a Program run alone (`[gpu.surface-workbench]`, W017). **Views are not exported**, so the C export and the macOS app have no surfaces at all ([stage 6 design](2026-12-15-stage-6-native-macos-design.md), item 1 and section 4).
- The ladder's rung 4 legs could accumulate only on the CPU (in `step`, into an `image`) or by taking several samples per draw ([phase 2 findings](2026-12-17-ambition-ladder-phase-2-findings.md)). The Opus ceiling probe's kit-side failures were "never compiled its shader on a driver" and "its GPU picture cannot accumulate". Both rung 4b legs reported that the Mac app has no GPU path.
- Backlog entries this answers ([backlog](backlog.md)):
  - "images and samplers in `gpu` functions" (2026-12-07)
  - "multi-pass rendering and accumulation on the GPU" (2026-12-07, un-parked 2026-12-17)
  - "a uniform buffer or texture for captures past the uniform limit" (2026-12-07)
  - "a GPU image pipeline" (2026-11-27). Its rulings stand: **WebGL2 first, and passes and buffers declared without assuming WebGL** (Ben, 2026-12-03); **kernels written in Bench, so one definition gives the CPU twin and the shader** (Ben, 2026-11-29).
  - "derived outputs beside run state" (2026-11-27). Section 4 recommends exactly that entry's shape for GPU pictures.
- The data-texture sketch ([2026-12-16](2026-12-16-data-texture-capture-sketch.md), leaf vA4Z1F) is section 8's starting point. This doc differs from it on two points: the capture becomes automatic, and words go in an integer format.

## 2. What was measured

All rows were measured on this Mac (Apple M5 Pro, macOS 27.2.1) on 2026-12-18, in the page's own context (`canvas.getContext("webgl2")` with no attributes, as `web/gpu.js` `contextOf` makes it). Brave ran headless through `scripts/host-conformance/chromium.js` with `GPU_FLAGS`, and WebKit through `sleepy` (`scripts/host-conformance/sleepy.js`). Commands: `node scripts/host-conformance/gpu/texture-probe.mjs chromium|sleepy` and `node scripts/host-conformance/gpu/word-probe.mjs chromium|sleepy`. Both probes are in the session scratchpad (`/private/tmp/claude-501/s/537637976769/scratchpad/`). Section 10 asks the integrator to file them under `scripts/`. **The two engines gave identical results in every row.**

| Question | Brave (WebGL 2.0, "OpenGL ES 3.0 Chromium") | WebKit (sleepy) |
|---|---|---|
| `EXT_color_buffer_float`; an RGBA32F texture as a complete framebuffer | present; complete | present; complete |
| `EXT_float_blend`, `OES_texture_float_linear`, `EXT_color_buffer_half_float` | all present | all present |
| **Ping-pong accumulation**: 64 passes into two RGBA32F targets at 16×16, each pass `texelFetch(prev) + sample`, against an `f32` sum, in pass order, of the GPU's own per-pass samples (read back separately; values up to 77,173, negative values, and `sin`) | **1024 of 1024 components bit-exact** | 1024 of 1024 |
| **Additive blend** (`ONE, ONE`) into one RGBA32F target, the same 64 samples | **1024 of 1024 bit-exact** | 1024 of 1024 |
| RGBA8 `texelFetch`: is byte `c` read as `f32(c / 255)`? | 1024 of 1024 exact | 1024 of 1024 |
| **Hardware `LINEAR` filtering** of RGBA8, from 0 to 255 over 256 steps, against the exact lerp | **worst 1.96e-3** (half an 8-bit step: the filtered result is rounded to 8 bits) | 1.96e-3 |
| Words through a texture: 16 words including NaN bit patterns (`i32` -1 is `0xFFFFFFFF`), infinities, a denormal and -0, read back with `floatBitsToUint` (RGBA32F) or directly (RGBA32UI) | RGBA32F 16 of 16; RGBA32UI 16 of 16 | same |
| `MAX_FRAGMENT_UNIFORM_VECTORS`, `MAX_TEXTURE_IMAGE_UNITS`, `MAX_TEXTURE_SIZE`, `MAX_UNIFORM_BLOCK_SIZE` | 1024, 16, 16384, 16384 bytes | same |
| Default-block `uniform float a[n]` against M = 1024 vectors: `n` = M - 2, M + 8, 2M, 4M - 8 | links, fails, fails, fails | same |
| Two `float` arrays of M - 2 each; four of M - 2 | **both fail** | same |
| `uniform vec4 a[M - 2]` (4,088 floats); `vec4 a[M + 8]` | links; fails | same |
| `struct { int count; float items[M - 4]; }` | links (count plus items = M - 3 rows) | same |

**What the rows say.** Float render targets and accumulation work on both engines the kit tests, and the GPU's own adds are exact `f32` adds in pass order, both by ping-pong and by blending. So the GPU and the CPU can disagree only about *the per-pass sample*, never about the sum. Hardware bilinear filtering of an 8-bit picture misses the kit's 1e-3 figure by about 2x, so `sample` must be Bench arithmetic over `texelFetch` (section 3).

**The std140 question (the sketch's open point): settled. There is no 4x lever in the packing.**

- **For a uniform *block*,** the OpenGL ES 3.0.6 spec (section 2.12.6.4, the standard uniform block layout, rule 4) reads: *"If the member is an array of scalars or vectors, the base alignment and array stride are set to match the base alignment of a single array element, according to rules (1), (2), and (3), and rounded up to the base alignment of a vec4."* So a `float[]` strides 16 bytes in std140. The tight 4-byte stride the sketch remembered is std430's. GLSL ES 3.20 allows std430 "only for shader storage blocks; a shader using the std430 qualifier on a uniform block will result in [an error]" (GLSL ES 3.20, section 4.4.4), and ES 3.0 has no storage blocks at all.
- **For the default block,** which is what the kit uses, GLSL ES 3.00 (revision 6) promises no packing. It says only that there is "an implementation dependent limit on the amount of storage for uniforms" (section 4.3.5). Its packing algorithm (section 11, "Counting of Inputs and Outputs") covers vertex outputs and fragment inputs, not uniforms. The ES 3.0 API spec (section 3.9.1) counts the limit in components (`MAX_FRAGMENT_UNIFORM_VECTORS` is the component count over 4), which *would* allow 4 floats a row. **Both measured engines count one row per `float` element anyway**, and do not let two float arrays share rows (the table above).

So the kit's R008 count (one row per array element) is the true count on the engines the kit runs on. It is not conservative. **One correction follows:** `Module::uniform_rows`' doc comment cites "GLSL ES 3.00 (appendix A.7) packs uniforms no looser", but revision 6 has no such text for uniforms. The comment should cite the measurement instead (slice 1 fixes it). A real 4x does exist, but only if the kit repacks a list's words into a `vec4` array itself (the `vec4 a[M - 2]` row). Section 8 weighs that lever and passes it over.

Spec text was taken from the Khronos registry PDFs (`es_spec_3.0.pdf`, `GLSL_ES_Specification_3.00.pdf`) and HTML (`GLSL_ES_Specification_3.20.html`), with a standard-library text extractor (`scripts/host-conformance/gpu/spec-text.py`, scratchpad).

**What I could not measure:**

- **Ben's M1 Air** and **iOS Safari**: neither engine nor extension was checked there.
- **A GPU from another vendor** (whether its adds are exact `f32`).
- **Speed**: passes per second at a real size. Headless timing is not trustworthy, and no path-tracer shader was run.
- **RGBA32UI under `texture()`**: not needed, since a data capture uses only `texelFetch`.
- **Metal and MSL**: nothing was run.
- The RGBA32F NaN-bit row holds on this Mac. I found no spec text that promises it, which is why section 8 uses the integer format.

## 3. Question 1: the shape

**The primitive.** A texture *row* joins the uniform table, beside the uniform rows: `{name, format, width, height}`, where `format` is one of RGBA8, RGBA32F or RGBA32UI. A draw carries each texture's bytes after its words. The page's whole job is to make the texture (`texImage2D`, `NEAREST`, `CLAMP_TO_EDGE`), bind it to a unit and set the sampler's `uniform1i`. It re-uploads only when the bytes changed, as `[image.draw]` already does for pixels. This is the sketch's rule, generalized: **the kit decides the layout, the page moves the bytes.** One host-side trap, found by the probe: WebGL refuses a draw (`GL_INVALID_OPERATION`, "feedback loop formed between Framebuffer and active Texture") when *any* unit holds the texture being written, even if the shader never reads that unit. The page must clear the target's unit before each pass. That is plumbing, not a decision.

**In the GPU LIR:** two new nodes, `TexelFetch(texture, ivec2) -> vec4f | uvec4` and `TextureSize(texture) -> ivec2`, and a `GType::Texture(format)` that only a uniform may hold. There is no `texture()` node and no sampler state in the LIR. Hardware filtering is refused by design (bilinear is 1.96e-3 off, section 2), so every filter is Bench arithmetic over fetches, and every backend gives the same meaning. Both nodes have WGSL (`textureLoad`) and MSL (`texture.read`) spellings, so the LIR stays backend-neutral, as the 2026-12-03 ruling asks.

**The image type, and the options for it:**

| Option | What it is | Cost | What it breaks or adds |
|---|---|---|---|
| **I1. `host.Picture` is the GPU image type** (recommended) | A capture of type `Picture` (`{width: int, height: int, rgba: Bytes}`, [HOST.md](../bench/HOST.md) `[host.picture]`, top row first) lowers to an RGBA8 texture row plus two `int` uniforms. It is read only through `shade`'s `texel(<picture>, <i>, <j>) -> vec4f`, `sample(<picture>, <uv>) -> vec4f` and the picture's `width` and `height` | No new type. `texel` has a Bench body (index `rgba`, divide by 255, indices held to the edge, zero for an empty picture), which is the CPU meaning the interpreter runs. The lowering maps that one function to `TexelFetch`. `sample` is plain Bench (four `texel`s and `mix`), so it lowers with no special case | Adds one lowering intrinsic tied to a kit package's function, which is new machinery: bench-gpu has to recognize `shade.texel` by its declaration. `pic.rgba[<i>]` read directly in a `gpu` function stays R002 |
| I2. A new `Image<format>` type (an RGBA8 or float image as a value) | General: a float image could also be a pass's output, passed to another pass | A type in the checker, a constructor, conversions from `Picture` and from lists, and a spec section | Two image types for one picture (`Picture` and `Image`). That is a second mechanism, against "smaller API surface", until a pass graph needs one value naming another pass's output |
| I3. Capture `Bytes` with a width argument (`texel(<bytes>, <width>, <i>, <j>)`) | Minimal | Smallest lowering | `Bytes` carries no shape, so every call site repeats the width and the format is a guess. Easy to misuse |

**Recommended: I1.** It serves the photo filter as written. Its State already holds the preview's RGBA bytes and its size, so a view builds `Picture(width: <w>, height: <h>, rgba: <bytes>)` in a `let` and captures that. I2 waits for a pass graph, the "a pass reads another pass" trigger in section 9's open list.

**Limits:**

- **Texture units:** 16, the ES 3.0 floor and what both engines report. The count covers pictures, data captures and the accumulation source. Past it is a new refusal, R012.
- **Picture size:** I recommend the ES 3.0 floor for `MAX_TEXTURE_SIZE` (2048), not the measured 16384, for the same reason R008 uses 224 and not 1024. A picture's size is a value, so this is a run-time finding: the surface draws nothing and says why, as a failed build is answered today.
- **Open for Ben:** whether 2048 is too tight for a photo workbench (darkroom's preview is 480).

## 4. Question 2 (the main fork): where accumulation state lives

The terms used below:

- **The record** is `wb-run`'s log of outside inputs plus a sha256 of the state at each hashed step. Replay must reproduce those hashes ([wb-run](../crates/wb-run/README.md)).
- **The parity figure** is 1e-3 per component, alpha exactly 1 (`[gpu.agree]`).
- **Ben's ruling 1** (2026-12-16, [ladder design](2026-12-16-ambition-ladder-test-design.md), Rulings) holds a sampled picture to a statistical figure (mean error and an outlier-pixel fraction, both sides sharing a counter-based RNG and the sample index), and holds a deterministic first-hit pass to 1e-3.

### The options

- **O1. GPU-only, undefined.** The page keeps a running buffer per surface and adds to it every frame until something changes. Nothing anywhere says what the picture *is*: its value is "whatever this GPU reached by now".
- **O2. A Bench value in the Program's state.** The state holds the buffer (`[f32]` or a `Picture`). Either the GPU writes it and the page reads it back into the state each step (O2-GPU), or `step` computes it on the CPU (O2-CPU, which is what the rung 4 legs did).
- **O3. A derived output, defined (recommended).** The view declares `passes: <n>`, and the shader takes the pass index. **The picture is defined as `show(sum / f32(n))`, where `sum` is the `f32` sum of the shader's result over passes `k = 0, 1, …, n - 1`, in that order, for fixed inputs.** The buffer lives wherever the backend computes it (on the page, two RGBA32F targets per surface). It is never in the state, the hash or the record, because it is a pure function of the shader's inputs (captures, params, the frame rectangle, the grid size) and `n`, and every one of those is already determined by the record. The page approaches the definition progressively, at the pace its GPU allows, and a read or a shot asks for the definition itself.
- **O4. A Program-owned handle, host-resident** (the brief's middle option). The state holds a small handle `{epoch, passes}`. The Program advances `passes` in `step` and bumps `epoch` to restart, and the buffer lives on the host. Because passes are tied to steps, the buffer is a deterministic function of the *whole record*, so it can carry history: an input that changes mid-run without a restart is legal.

### What each does to every part of the kit

| | O1 GPU-only | O2-GPU state, read back | O2-CPU state, in `step` | **O3 derived (recommended)** | O4 handle |
|---|---|---|---|---|---|
| Per-step state hash | untouched | **hashes the buffer**: about 6 ms a step at 256² RGB `f32` (7.7 µs/KB, the ladder design section 4.5's figure); and the hash depends on the GPU's vendor | hashes the buffer, about 6 ms a step at 256² | untouched (`passes` is view output, not state) | hashes a few words |
| Record and replay | the inputs replay; the picture is not part of the record | **replay on another GPU diverges** (its `sin` differs, so its bits differ, so its hash differs): this breaks the record's contract | exact | the inputs replay; the picture is recomputable from them | the handle replays exactly; the picture needs the whole log replayed pass by pass |
| `wb run` and `wb gpu`'s CPU reference | none: nothing to compare with | would have to rerun the GPU | is itself the picture | **`wb gpu --passes <n>`**: the interpreter computes the definition (`n` × pixels × the shader) | must replay the log to the instant, then run the passes |
| The interpreter produces "the same picture" | no definition to produce | not by bits, ever | yes, exactly | **yes, by definition**: the interpreter *is* the definition | yes, after a full replay |
| The C export | no surfaces (views are not exported) | an RGBA32F state field and no GPU | yes (today's route) | no surfaces today; the author's CPU route reproduces the definition exactly if it sums in pass order (below) | no surfaces; a handle without a buffer |
| The wasm backend (hooks) | no change | a large state on every step | a large state | no change | no change |
| Native macOS (Metal) | nothing until views or surfaces export | as for C | yes (today's route) | the same pass plan in MSL when surfaces come to native (section 6) | as for O3, plus pass and step alignment |
| The page | simplest | a GPU-to-CPU readback every frame (a stall), and megabytes per step to the run worker | slow (rung 4's minutes per picture) | a progressive job per surface; losing the context costs only a restart | progressive, but **paced by the Program's clock**: an idle GPU, or a lag the Program cannot see |
| Pixel debugger | cannot explain an accumulated pixel | the read-back value | yes | traces pass `k` of a pixel, and shows the mean from the reference | traces pass `k`, after a replay |
| Serves history (an EMA over a live feed, a simulation) | by accident | yes, slowly, and not across GPUs | yes, slowly | **no**, by design (section 7) | yes |

### What "the same picture" means under each option

- **O1:** nothing. Two runs on one machine differ by how long each ran.
- **O2-GPU:** bit-identical, which no two GPUs give. The option fails on its own terms.
- **O2-CPU:** bit-identical across CPUs (`[num.math-bits]`), at CPU speed.
- **O3:** the definition, which the interpreter computes exactly. A GPU's result is held to it in two ways:
  - **A deterministic shader stays within 1e-3**, with no figure change. If every pass is within 1e-3, so is the mean, since the mean of differences is bounded by their maximum. The measured sums are exact, so a sum adds no error of its own. GLSL's division by `n` may be inexact within its precision, but the figure has room for that (unmeasured).
  - **A sampled shader** (the path tracer, a pupil-sampled lens blur) follows ruling 1's statistical figure. Accumulation *helps* it: a pixel whose path diverges in a fraction `p` of passes is off by at most `p` times the divergence, not by the whole divergence, as a single-pass comparison is.
- **O4:** O3's figure, but only after a whole-log replay, and only if every backend aligns passes with steps identically.

### The CPU route ("render on a computer without a graphics card, and get the same picture")

Under O3 that request has a precise answer. The definition is a Bench formula over a Bench function, so a Program that also renders on the CPU (in `step`, into an `image`, as the rung 4 legs do and as the C export and the Mac app must today) gets *the same picture* when its loop sums the same function over the same pass indices in the same order, then divides once. The book recipe says exactly that. A kit-provided CPU raster of a surface (the lifted function compiled and run per pixel by the host, outside the state) would make the route automatic on every backend. It is section 6's option M2, not in the first slices.

### Recommendation: O3

It is the only option that keeps every existing contract (the record, replay, the hash, the parity figure, no JS decisions) and still lets the GPU go fast. It also gives the interpreter an exact meaning to check against. Its costs:

- **History-dependent pictures are out.** Section 7 names who that loses.
- **The Program cannot see progress.** "312 samples so far" on a heads-up display would need the page to report progress as a recorded input (the way a clock tick is). That is listed for later, not built.
- **Rendering the reference is slow:** `n` × pixels interpreter calls. A small grid and pass count serve for a parity check. For a whole picture, run the CPU route compiled, not the interpreter.

### The Bench spelling (placeholders, for the guide and the spec)

```
surface(<shader>, .(x: <x>, y: <y>, width: <w>, height: <h>, passes: <n>, show: <display>))
```

- With `passes`, `<shader>` is `gpu (vec2f, int) -> vec4f`, where the second input is the pass index from 0 to `<n>` - 1. Without `passes`, it is `gpu (vec2f) -> vec4f` as today. A mismatch is a new W code, beside W007.
- `<n>` is an `int` the view computes: a constant, a param or a state field.
- `show` is optional. `<display>` is `gpu (vec4f) -> vec4f`, run on the mean (a tone curve, an exposure). When it is absent, the mean is drawn as it is. A sampled shader should return linear light and tone-map in `show`. Mapping each sample before the mean is a bias, and the guide should say so.
- On the page this is two programs that one module emits:
  - **accumulate** (`sum + shader(uv, wb_pass)`, ping-pong between two RGBA32F targets)
  - **display** (`show(sum / n)` into the canvas)
- `wb_pass` is a host uniform beside `wb_resolution` and `wb_frame`, sent per pass and never in the table's words.
- A read (`GPU_READ`, the parity driver) runs all `<n>` passes in the scratch context and returns the definition, never the partial picture on screen.

**The progressive job is host plumbing.** The page advances each accumulating surface every animation frame, within a fixed per-frame time budget (a host constant, like the frame clock), until it reaches `<n>`. It stops while the tab is hidden, as `requestAnimationFrame` already does. The *application's* decisions (`<n>`, the shader, the display function) all come from Bench. The page decides only how many passes fit in a frame, which is a property of its GPU, like a frame rate.

**Ping-pong, not blending, on the page.** Both were measured exact. Ping-pong needs only `EXT_color_buffer_float`; blending also needs `EXT_float_blend`. Ping-pong also leaves room for a later `previous`-value input (section 9). Blending saves one fetch per pixel, which is noise next to a path-tracer sample. A context without `EXT_color_buffer_float` must answer a failure ("this GPU cannot accumulate"). It must not fall back silently to half floats (RGBA16F) or to a single pass.

## 5. Question 3: how a Program restarts accumulation

| Option | Who decides | Cost | What it breaks |
|---|---|---|---|
| **R1. Automatic: any change in what the shader reads restarts** (recommended) | the kit | none. The core already sends a draw "when its inputs changed" (`crates/wb-ui/src/surface.rs`'s module comment: the draw is sent only when captures, params, size or frame change, per canvas). The page restarts on every draw to an accumulating surface, and on a change of `<n>` down to below the passes done | nothing O3 promises. While a slider drags, the picture restarts each frame and shows few-pass noise, which is how every progressive renderer behaves, and correct |
| R2. Explicit: the author passes `epoch: <k>`, and only a change restarts | the author | one attribute | a forgotten epoch silently smears two inputs into one picture, and the picture stops being a function of (inputs, `n`). That turns O3 into O4 |
| R3. Both | either | the union | R2's silent wrongness stays reachable |

**Recommended: R1.** The author gets an explicit restart for free: change something the shader reads (a seed param, a counter captured into the lambda), or set `<n>` to 0 for a step. Under R1, "the view changing" restarts only when the change reaches the shader. A state field the shader does not capture leaves the picture alone, which is right because that field cannot change the picture. Changing the window's or the frame's size restarts, because the pixel grid moved.

The page never compares words: the restart rule is the core's existing dedup. The only new fact the page needs is "this draw belongs to an accumulating program". (The surface.rs claim is from reading the code: verify it with the slice's first test.)

## 6. Question 4: the macOS app (Metal) and the C export

**Today neither has any surface**, with or without memory: views are not exported, and the native app draws pictures from state through `main.c`. Both rung 4b legs found this. So "what do they do with a surface that has memory" is really "what do they do with surfaces".

| Option | What | Cost | Notes |
|---|---|---|---|
| **M1. The MSL emitter and a Metal pass plan** (recommended for native, when stage 6 trigger (b) fires) | bench-gpu emits MSL from the same LIR. The macOS platform runs the same two-program plan (accumulate by ping-pong, then display) into an `MTKView` or `CAMetalLayer`. Pictures and data captures become `texture2d` and `device` buffers | a design leaf already named in the stage 6 doc (section 4, trigger (b)); large | MSL has buffers, so a data capture there needs no texture (the sketch's section on Metal). Exactness of `f32` adds on Metal is unmeasured, but the measured page runs ANGLE on this Mac's GPU, so it is likely |
| M2. A CPU raster of the surface | the lifted function compiled (C, or wasm on the page) and run per pixel by the host's raster loop, outside the state, progressively. It realizes the same O3 definition exactly | needs views exported, or at least a surface's shader and captures as a C entry point; medium to large | also answers "a computer without a graphics card" on the page with no author code. It is the "CPU fallback" that `[gpu.where]` rules out today for refused shaders, so it would need Ben's ruling to change that sentence |
| M3. Nothing; the author's CPU route only | today | none | O3 makes the author's route *checkable* against the definition, but the author must write it |

**Recommended:** M3 now, which the O3 definition makes honest; M1 when stage 6 trigger (b) fires (rung 4b's speed ratio, still unmeasured); M2 parked with a trigger (a native or no-GPU target that must show a surface without the author writing a CPU path). **The C export:** M3 permanently, unless M2 lands. C has no GPU, and an ESP32 has no screen to accumulate on.

## 7. Question 5: readers that are not a path tracer

Per "Serve more than the founding examples": the design must serve each of these, and each slice's dogfood includes one.

- **The photo filter** (`examples/photo-filter`, the `darkroom` package; stage 6's named non-game dogfood). **Binding for slice 1.** Today it filters on the CPU in `step`, from `original: Bytes` into `shown: Bytes`. With slice 1, a view captures `Picture(width: <w>, height: <h>, rgba: <bytes>)`, and its blur, brightness, contrast and gray become one `gpu` function of `texel` reads: neighborhood reads, one pass, no memory. The CPU save path stays as it is, and parity holds the GPU preview to it.
- **A heat map of a sensor grid** (a field-sensor or thermal-camera workbench: a non-game, non-tracer, non-founding reader, which a dogfood leg would build). **Binding for slice 2.** A Program holds a grid of readings, `[f32 max <n>]`, with `<n>` well past 221. The view smooths it with Bench bilinear interpolation over the list (a data capture, read with plain indexing), with no picture involved. This is the R008 reader that is not a CSG scene.
- **Lens Bench's chart through the lens** (`examples/lens-bench-live`; the per-pixel view `[gpu.serves]` already names). **Binding for slice 3.** Today each pixel traces one ray. With `passes`, pass `k` samples one point of the pupil and one wavelength, and the mean is the chart as the lens really renders it: blur, vignetting, lateral color. This is "GPU-rendered lens charts", the third un-park condition of the 2026-11-27 pipeline entry. It is Monte Carlo, but not a path tracer.
- **Not served, on purpose: reaction-diffusion live on the GPU** (`examples/reaction-diffusion`). Its grid is the Program's state, changed by brush strokes mid-run, so its picture is a function of the whole input history, not of (inputs, `n`). Under O3, a brush stroke would restart it. Its honest GPU form is "a Program's `step` on the GPU" (simulation state as a GPU buffer, advanced per step, recorded), which is a different and larger design. It stays on the CPU, where it runs compiled today. **Un-park trigger** (goes to the backlog): a workbench whose GPU simulation must take input while it runs, at a size the CPU cannot step.

## 8. Data captures past R008 (use (b))

The levers, measured in section 2:

| Lever | Capacity at the 224-row floor | Cost | Verdict |
|---|---|---|---|
| L1. Repack a list's words into a `vec4` array (`items[i >> 2][i & 3]`) | 4x for an `f32` list, about 1.3 to 2x for records | a second layout in the emitter and the table | passed over: a modest gain for a second layout, and still capped |
| L2. A uniform block (UBO) | 16,384 bytes (4,096 words); std140 still strides scalars at 16 bytes (rule 4), so this also needs L1's repacking | a second upload route (`bindBufferBase`) and std140 offsets | passed over. The ladder design's D11 preferred it "before a data texture", but that was before samplers were in scope. With textures built for (a) and (c), a UBO is a second mechanism |
| **L3. A data texture** (recommended) | 2048 × 2048 texels × 4 words at the floor (16M words) | the sketch's estimate (700 to 1,100 lines), much of it shared with slice 1's plumbing | the one route past R008 |

**Two changes to the sketch:**

1. **Automatic, not a surface attribute.** The sketch chose `data: [<xs>]` so that the author would see the decision. But the two kinds are the same Bench value, the interpreter and `compare` never see the difference, and the table is the kit's own wire. An attribute is API surface for a lowering decision, and an agent has to learn it in order to get past a refusal the kit could have avoided. The rule: **when the table would pass R008, the lowering moves list captures, largest first, into data textures until it fits.** R008 then fires only when what is left overflows, and R012 when units run out. Every program that fits today emits byte-identical GLSL, so no golden changes and no speed changes. Ben would choose the attribute instead if he wants an author to opt in to the speed difference between fetches and uniform reads. That difference is unmeasured, and likely small next to a scene loop.
2. **RGBA32UI, not RGBA32F.** Words are fetched as `uvec4` and cast (`uintBitsToFloat`, `int(...)`), so every word is exact by construction. NaN bit patterns survived RGBA32F on this Mac (section 2), but `i32` -1 *is* a NaN pattern, and I found no promise that a float texture keeps it on every GPU.

Everything else stands as the sketch has it: `words_of` layout, the zero-on-miss fetch matching zero-filled items (measured), and `count` as a one-word uniform.

## 9. Question 6: slices

Each slice ships and tests alone, starts from a red probe, and builds on the one before. Sizes include tests and are estimates. The leaf proposed pictures, then data captures, then accumulation. I keep that order: slice 1 builds the texture plumbing the other two share, slice 2 is the smallest use of it, and slice 3 is the only one that touches the page's pacing.

1. **Pictures in `gpu` functions** (about 900 to 1,300 lines).
   - **What:** the texture row (`wb-abi` GpuTable version 10, `web/abi.js`), the draw's bytes, `web/gpu.js` upload and binding (with the feedback-loop guard), the LIR nodes and `GType::Texture`, `shade.texel` and `shade.sample` (Bench bodies, with `texel` as the lowering intrinsic), R012, `[gpu.types]` admitting a `Picture` capture, the `uniform_rows` comment fix, and `wb gpu` printing the texture rows.
   - **Red probe:** a view whose lambda captures a `Picture` and returns `texel(<pic>, <i>, <j>)` is refused today (R002 on `Bytes`). The test expects it to lower, to emit `texelFetch`, and to match the interpreter on a fixed 8×8 picture. Then a gpu-parity case: a 3×3 blur of a fixed picture, within 1e-3 on both engines.
   - **Dogfood:** the photo filter's preview on the GPU.
2. **Data captures** (about 500 to 800 lines, sharing slice 1's plumbing).
   - **What:** the automatic spill, RGBA32UI, the `count` uniform, `Index` over a data capture.
   - **Red probe:** the sketch's `probe.bench` shape, `[f32 max 1000]`, refused with R008 today. The test expects it to lower, and the gpu-parity case to hold within the figure. A program that fits today must emit byte-identical GLSL (golden unchanged).
   - **Dogfood:** the sensor heat map, and the ladder's scene 4 (forty marbles).
3. **Accumulating surfaces** (about 1,000 to 1,500 lines).
   - **What:** the `passes` and `show` attributes and their W code, the two-input shader slot, the accumulate and display programs, `wb_pass`, the page's progressive job and restart rule, a read of `n` passes, `wb gpu --passes <n>`, the gpu-parity `--passes` flag, the pixel debugger's pass index, and the spec text replacing `[gpu.surface-not]`'s "keeps nothing from one frame to the next".
   - **Red probe:** `surface(<shader>, .(…, passes: 4))` is W007 today. The test expects it to check and to produce a reference equal to the hand mean of four interpreter passes. Then a parity case with a *deterministic* two-input shader (a jittered supersample): accumulated within 1e-3 on both engines.
   - **Dogfood:** Lens Bench's chart through the lens, and the gpu.md recipe ("a picture that builds up").
4. **The guide and the ladder's rung 4c** (about 150 to 300 lines of harness and docs). gpu.md gains the recipe, the bias warning about tone-mapping before the mean, and the CPU route's summing rule. Then section 10's rung 4c. Its probe is the harness's own: a check that reads a leg's accumulated readback fails on a fixture until the readback exists.
5. **Not in this plan, each behind its own trigger:**
   - M1, Metal (stage 6 trigger (b))
   - M2, the CPU raster (section 6)
   - a `previous`-value input for per-pixel recurrences (a max-hold or a long exposure; triggered by a reader that needs one)
   - I2, image values for pass graphs and denoising (triggered by a pass that must read another pass)
   - progress as a recorded input (triggered by a Program that must show its pass count)
   - the GPU `step` (section 7's trigger)

The leaves (a `tasks:` block for `job import --parent p6EXn9`) are written after Ben rules, so that they carry his choices rather than mine.

> **Slice 3 built (s-acc, 2026-12-18), with the design's names changed in two places.** The node is `accumulate(<shader>, .(…, passes: <n>))` and `accumulateShown(<shader>, <show>, .(…))`, not `surface(..., passes:)`: a `surface`'s shader slot is the typed `gpu (vec2f) -> vec4f`, Bench has no overloading, and a record such as `Attrs` cannot hold the `show` function (A032), so `show` is a constructor argument. `passes` is an `Attrs` field; a missing or out-of-range one is **W020**, and `passes` on a `surface` is W007. The wire needed no new request and no `VERSION` bump: both programs list an `RGBA32F` texture row `wb_acc` that carries no texels (`GPU_ACCUMULATOR`), and a draw of such a program is its own words, then the show program's id, the passes and the show's words. The page restarts at pass 0 on every draw and reads nothing back; only a `GPU_READ` runs all the passes (in the scratch context) and answers the definition. Measured 2026-12-18 on this Mac: `gpu-parity` case `accum-64` (16 jittered passes, three param sets, 64 px) worst 0.000000 on WebKit through sleepy and on the Chrome engine (ANGLE Metal, Apple M5 Pro); held to a 15-pass reference it is outside the figure (0.0545), so the case measures the sum. Not built: the pixel debugger's pass index (`wb gpu --pixel` says so), keeping the sum when only `passes` grows (the page restarts), and a per-pass time estimate for the page's pacing (it paces by a fence: double when the last batch had finished by the next frame, hold when a frame late, halve while still pending). A `GPU_READ` of an accumulating draw runs in chunks with a `finish` between and is refused past 2^32 pixel-passes.

## 10. Question 7: what this does to the ambition ladder

- **Rung 4c: the same tracer request, unchanged,** run after slices 1 to 4 land. The kit's docs now carry the accumulation recipe, and the legs are not told it. One leg per tier (Sonnet, Haiku, Qwen).
- **Check 4.4 becomes the accumulated comparison:** `node scripts/gpu-parity/cli.js` drives the leg's surface at its own `passes` (or 64, whichever is smaller) at 64×64, against `wb gpu --passes <n> --readback`, under ruling 1's statistical figure. It is scored once Ben sets the bar the design proposed (at least 95% of pixels within 1e-3 and image means within 1e-3), or reported if he does not.
- **Checks 4.6 and 4.7 become scored for rung 4c only.** Rungs 4 and 4b stay "recorded, not scored", as ruled on 2026-12-17.
  - **4.6** passes when scene 4 renders on the GPU with all forty marbles (the automatic data capture should make that free).
  - **4.7** passes when the GPU accumulates (`passes`). A leg that accumulates only on the CPU while the GPU route exists is a docs finding, not a leg failure.
- **A new check, 4.10: GPU against CPU speed** (the leaf's "measured against the CPU"). The tool is the page's frame timing of the accumulating surface, in passes per second at 256×256, against the leg's CPU route, in samples per second from `wb run` step timing. The ratio is recorded, with nothing else running on the machine.
- **4.3 ("one function, two backends") gains a sharper reading:** does the CPU route sum the same function over the same pass indices (section 4), so that it renders the *same* picture?
- **Rung 4b's speed ratio** stays CPU against the page until M1. Rung 4c's 4.10 supplies the page's half of that ratio, which phase 2 could not measure.

> **Ben, 2026-12-18:** a full GPU-to-CPU readback every frame is not acceptable; readbacks must be opt-in or as-needed. The recommendation (O3) already has none in the normal path: the picture is drawn on the GPU and shown, and only an explicit `GPU_READ` (the parity driver, tests, the pixel debugger, `wb gpu --readback`) reads floats back. O2-GPU (state read back every frame) was passed over for exactly this stall. Binding constraints for slice 3 and later: no code path may read back unless a caller asked for that read; a Program that later needs GPU results on the CPU gets an explicit request whose answer is a logged input, delivered asynchronously (a pixel buffer and a fence, not a blocking `readPixels` in the draw path); the page's per-draw copies of the words buffer and per-paint texture compare (slice 1b review, O(picture size)) are a separate, CPU-to-GPU cost to bound when pictures grow.

> **Slice 4 built (s-rung4c, 2026-12-21).** `guide/topics/gpu.md` has the recipe, and rung 4c is the task `tracer-gpu` ([the ladder README](../scripts/guide-trial/ladder/README.md), "Rung 4c"). Two things differ from the list above. 4.4 does not run through `scripts/gpu-parity/cli.js`: `ladder/gpu-tracer.js readback` draws the leg's surface with the same `web/gpu.js` and computes the share within 1e-3 itself, which `wb gpu --readback` does not print. 4.6 is scored from a person's count of the marbles, because legs hold them in shapes no program counts for all. 4.10 times a `GPU_READ` of all the passes, not the page's frame pacing.

## 11. For Ben: each question, the recommendation, and what another ruling changes

| # | Question | Recommendation | If you pick another option |
|---|---|---|---|
| 1a | The image type | **I1: `host.Picture`, read through `shade.texel` and `shade.sample`**; no new type | I2 (`Image<format>`) adds a checker type and constructors in slice 1 (about +400 lines) and opens pass graphs early; I3 (`Bytes` plus width) is smaller but easy to misuse |
| 1b | Filtering | **Bench bilinear over `texelFetch`; no hardware filter** (1.96e-3, measured) | hardware `LINEAR` breaks the 1e-3 figure for 8-bit pictures: a figure override, or a per-format figure |
| 1c | Picture size limit | **2048 (the ES 3.0 floor)** | 16384 (measured here) serves full-size photos, and fails on devices at the floor |
| 2 | Where accumulation lives | **O3: a derived output, defined as the `f32` mean over passes 0 to `n` - 1; never state** | O1: no checkable picture, so 4.4 can never be scored. O2: breaks replay across GPUs, or (O2-CPU) is today's slow route. O4: adds history at the cost of pacing the GPU to the clock and a whole-log reference; reaction-diffusion then becomes reachable |
| 3 | Restart | **R1: automatic, on any change in what the shader reads (the core's existing dedup)** | R2 or R3 add an `epoch` attribute, and with it silent smearing; that is effectively O4 |
| 4 | Metal and C | **M3 now; M1 (MSL plus the Metal pass plan) at stage 6 trigger (b); M2 parked** | M2 now: a kit CPU raster serves no-GPU machines and native without author code, but needs views or shader entries exported and a change to `[gpu.where]`'s "no CPU fallback" |
| 5 | Second readers | **photo filter (slice 1), sensor heat map (slice 2), Lens Bench's chart through the lens (slice 3); reaction-diffusion explicitly not served** | another reader set changes each slice's dogfood leg, not the design |
| 6 | Order | **pictures, then data captures, then accumulation, then the guide and rung 4c** | accumulation first gets rung 4c sooner (by the length of slices 1 and 2) but builds the texture plumbing inside the riskiest slice |
| 6b | Data captures: automatic or an attribute | **automatic spill, largest first, only past R008; RGBA32UI** (differs from the sketch) | the sketch's `data: [<xs>]` attribute: one more name in `[gpu.surface-attrs]` for agents to learn; the author opts in |
| 6c | Ping-pong or blending | **ping-pong** (one extension fewer; leaves room for a `previous` input) | blending: one fetch fewer per pixel; needs `EXT_float_blend` |
| 7 | The ladder | **rung 4c after slice 4; 4.4 on the accumulated readback; 4.6 and 4.7 scored in 4c only; a new 4.10 for speed** | scoring 4.6 and 4.7 retroactively would re-judge rungs 4 and 4b against a kit they did not have |

**Also asked of the integrator, outside the design:**

1. File `scripts/host-conformance/gpu/texture-probe.mjs`, `scripts/host-conformance/gpu/word-probe.mjs` and `scripts/host-conformance/gpu/spec-text.py` under `scripts/` (perhaps `scripts/host-conformance/gpu/`), so section 2's figures can be rerun after a reboot clears the scratchpad.
2. Add section 7's reaction-diffusion entry and section 9's parked items to the backlog once Ben rules.
