# gpu-parity: the browser parity check for Bench's GLSL

Ben's call 3 for the GPU path: the GPU agrees with the IR interpreter within a figure the kit states, or the program is refused. Only a real GPU can show it, so this draws a surface's shader in a browser and holds the floats it reads back to the interpreter's. It is the Bench successor of shader-diff (the JS kit's harness, deleted 2026-12-09; last commit holding it `f17fc1ef`), and shares nothing with `kit/`.

The pieces, each in the layer that owns its decision ([the bench-gpu plan](../../project/2026-12-07-bench-gpu-plan.md), decisions 8 and 9):

| Piece | Does |
|---|---|
| `wb gpu` ([wb-commands](../../crates/wb-commands/README.md)) | for a `.bench` file, a surface and a grid: prints the GLSL, line map, uniform table and words, and the interpreter's reference pixels at pixel centers; with `--readback <file>` compares |
| `bench_gpu::compare` ([bench-gpu](../../crates/bench-gpu/README.md)) | the comparison: the figure (`TOLERANCE`, 1e-3 per color component, alpha exactly 1; an override only with a reason), the worst difference with its param set and pixel, and where its color came from |
| this folder | the thin driver: runs the verb, draws the shader in a page holding the real [web/gpu.js](../../web/gpu.js) (through `sleepy`), writes the floats to a file, runs the verb again to compare |

```sh
node scripts/gpu-parity/cli.js check      # every case below (release `wb`; time recorded below)
node scripts/gpu-parity/cli.js faults     # planted faults in the emitted GLSL: which the figure catches (about 10 s)
node scripts/gpu-parity/cli.js renderer   # what WebGL reports: vendor, renderer, float readback
node scripts/gpu-parity/cli.js pixel examples/fields-live/fields.bench --grid 150 --pixel 60,70 --set angle=2.4   # the pixel debugger: the interpreter's steps and the GPU's value of one pixel
wb gpu examples/fields-live/fields.bench --grid 150 --set angle=2.4,cx=75,cy=75   # the shader and reference, no GPU
wb gpu examples/fields-live/fields.bench --grid 150 --pixel 60,70 --set angle=2.4  # the same trace without the GPU half (`GPU value not read`)
```

`--json` gives `check` and `faults` as one JSON line. Exit codes: 0 all as expected, 1 a case is outside the figure (or a fault went unexplained), 2 usage or no usable `sleepy`. `wb` is built with `cargo build --release -p wb-cli` (or named by `$WB`): the driver, the prerelease test included, uses the release build, because the interpreter's reference of the warp takes about 17 minutes in a debug one.

**What it runs.** `lib.js` asks `wb gpu --json --no-reference` (the comparison computes the reference, once) for each case's GLSL, uniform table (hex of `GpuTable::encode`, the bytes the page is sent) and each param set's words; `pageHtml` joins `web/abi.js` and `web/gpu.js` into one script (imports dropped, `export` stripped, as `wb bundle` does, so it loads from `file://`) with the jobs inline; at load it makes `createGpu`, sends `program` and `draw` and `read` exactly as the core's requests would, and writes each read's floats (base64) into `#result`; `sleepy query ... --selector '#result'` returns them. The floats are written as little-endian `f32` and `wb gpu --readback` reads them. Nothing in the page is a copy of gpu.js: a change to its uniform rule, its float framebuffer or its row order shows here.

**sleepy and the sandbox.** sleepy launches WebKit through macOS services, so inside the Bash sandbox it fails; run it with the sandbox off. `sleepy eval` may be refused in a worktree-isolated agent (see [gpu-smoke](../gpu-smoke/README.md)), so the page runs its work at load and the driver only reads `#result` with `sleepy query`. Where sleepy is absent or cannot run, the CLI says why and exits 2, and the prerelease test skips with the same message.

## The cases and the figure

[`cases.js`](cases.js): **noise** (`bench/examples/noise-gpu.bench`: the shade package's `vnoise` and `fbm`, whose lattice step is floor, clamp, convert and a mask, over three scales at 64 px; continuous, so its worst, 1.8e-5 on `Apple GPU` 2026-12-07, is the driver's rounding itself), **lens** (`bench/examples/lens-gpu.bench`: a captured `[Optic max 16]`, a list of records the shader loops over for every pixel, which reaches the GPU as a uniform struct with an array and is set leaf by leaf; 64 px over `power=0.02`, `0.045`, `0.005`; continuous, worst under 5e-7 on `Apple GPU` 2026-12-07, so below the figure by three orders), **chart** (`examples/lens-bench-live/lens.bench`, view `chartImage`; a `Case`'s `view` is `wb gpu --view`: a test chart traced per pixel through the doublet, 12 rays a pixel through three spherical surfaces in `f32` from a captured `[Optic max 16]`; 64 px over `object=500`, `250`, `1500` mm; continuous, its grid lines and vignetting weight having soft edges, so it measures the figure: worst 6.4e-5 at 64 px and 9.5e-5 at 150 px (the corner pixel, `object=2000`) on `Apple GPU` 2026-12-07, no override), **blur** (`bench/examples/blur-gpu.bench`: a fixed 8 by 8 `host.Picture` under a 3 by 3 blur of `shade.texel`, the first case with a texture, so the page's upload, unit binding and `texelFetch` are held to the interpreter's `texel`; 64 px over `gain=1`, `1.7`, `0.6`; each pixel center falls inside one texel, so no tie; worst under 1e-7 on `Apple GPU` through WebKit and on the Chrome engine (ANGLE Metal, Apple M5 Pro) 2026-12-18), **accum** (`bench/examples/accum-gpu.bench`: an accumulating surface, VIEWS.md `[gpu.accumulate]`: a disc over a checker drawn as the mean of 16 jittered passes, the jitter a function of the pass index in integer arithmetic so both sides take the same points, with a `show` that tone-maps the mean; the job is the page's two programs and a draw that carries the show's id, the passes and its words, and the check is a read, which runs all the passes in the scratch context; 64 px over `gain=1`, `1.7`, `0.6`; worst 0.000000 on `Apple GPU` through WebKit and on the Chrome engine (ANGLE Metal, Apple M5 Pro) 2026-12-18; held to a 15-pass reference it is outside the figure (0.0545), so it measures the sum; `node scripts/gpu-parity/cli.js check --passes <n>` sums n passes in the accumulating cases, a deterministic shader keeping the 1e-3 figure), **data** (`bench/examples/data-gpu.bench`: 300 marbles, a record of three `f32`, an `int` that is -1 on every third and a flag, and a 1000-sample `[f32 max 1000]`, each far past the uniform limit, so each is an RGBA32UI data texture the page uploads and the shader reads a word at a time; 64 px over `gain=1`, `1.7`, `0.6`; worst 0 on `Apple GPU` through WebKit 2026-12-18, run with `WB=<release wb>`), and the fields sketches, one file each in `examples/fields-live/` (a package has one `language` and one `ui`, so they cannot share a file; `use shade` is built in, like `view`): **swirl** (`fields.bench`) at 150 and 74 pixels, over the param sets of bench-gpu's swirl tests (`angle=2.4,cx=75,cy=75`; `angle=-5.5,cx=40,cy=110`; `angle=0,cx=150,cy=0`); **bulge** (`bulge.bench`) at 150 over the JS harness's three sets (`strength=0.85,cx=75,cy=75`; `0.2,60.3,80.7`; `1,0,150`); **domain-warp** (`domain-warp.bench`: shade's `fbm`, with `levels`, `palette` and `seed` as `int` params and `t` a param) at 132x90 over every palette crossed with every level (nine sets, each its own `t`, `seed` and `k`, as the retired JS harness's `warpCase`; continuous, worst 2.2e-4 on `Apple GPU` 2026-12-07); **domain-warp-stress** (the same file at the edge of its ranges: `scale=8,k=8,seed=99,levels=2`, `t` 0 and 600, each palette), the one case with a figure override (`figure: { tolerance: 1e-2, reason }`, the retired JS harness's `stressCase`): worst 5.181e-3 (marble, `t=0`, pixel (129, 71)), the figure and pixel the JS kit recorded in the M2 findings (5.18e-3), so the overshoot is not the JS kit's and its cause is still not established; and **coverage** (`coverage.bench`, the JS sketch without its image half: `fract`, `min`, `max`, `sqrt`, `atan2`, `pow`, `smoothstep` and the integer hash) at 64x48 over three sets (worst under 1e-6). The grids avoid ties: swirl's picture has hard edges (the grid's lines, the lens rim) and a pixel center on one would flip between two colors on any rounding difference, so the run would measure the tie, not the shader. At 150 a pixel center is `i + 0.5` of the book's panel and the lines sit at multiples of 10; 74 does not divide it, so its centers fall between the lines.

The figure is the kit's: 1e-3 per color component, measured in M2 ([the M2 findings](../../project/2026-11-23-m2-findings.md)), and alpha must read back exactly 1. A case may carry `figure: { tolerance, reason }`; the verb refuses a `--tolerance` with no `--reason`. Only the warp's stress case overrides it, with its reason in `cases.js`.

**What the figure measures on swirl.** Swirl's picture is piecewise constant, so a readback is either the reference's color or a flipped one; the worst difference of a passing run is 0, not a rounding error. The driver's `sin`, `cos` and `floor` are held to the figure only where they move a pixel across an edge. The `noise` case is the continuous one: it measures the figure itself (the M2 domain-warp's worst was 2e-4).

## Planted faults

[`FAULTS`](cases.js): 16 faults planted in the GLSL text `wb gpu` emitted (the interpreter's reference is never planted), run over swirl at 74 px with its three param sets, with an unplanted control that must pass. A fault is caught when the comparison fails. A fault expected to escape carries its reason (`escapes`), and `faults` fails if an escape has none, if one claimed is caught, if the control is outside the figure or if a planted shader does not compile.

Recorded 2026-12-07 on `Apple GPU` (vendor `Apple Inc.`, WebGL 2.0, through WebKit; float readback yes), `node scripts/gpu-parity/cli.js faults`: 13 of 16 caught.

| Kind | Caught | Escaped, with its reason |
|---|---|---|
| operator | `turn-adds` (`*` to `+` in the lens's turn), `rotate-sign` (`-` to `+`), `rim-compare` (`<` to `>`) | |
| constant | `red-nudged` (0.886 to 0.890, worst 4e-3), `radius-nudged` (63 to 64) | `red-nudged-small` (0.886 to 0.8865): 5e-4 is under the figure, so it is the figure's width, not a hole; only an exact comparison catches it |
| swizzle | `grid-reads-y`, `uv-swapped` (`wb_uv.yx`), `color-reordered` (`.bgra`) | |
| rounding | `pmod-no-floor`, `grid-cell-no-floor` | |
| spelling | `sin-as-cos` | `mediump` (`precision highp float` to `mediump`): this GPU runs mediump as 32-bit floats |
| alpha | `alpha-half` (0.5), `alpha-near-one` (0.9999, inside the figure but not exactly 1) | |
| frame | | `frame-origin-dropped` (`wb_frame.xy +` removed): swirl's frame starts at (0, 0), so the offset is zero and no recorded case can see it |

## The same cases on Chrome

[scripts/host-conformance/gpu/](../host-conformance/gpu/) runs these cases on the Chrome engine of the shared driver (a real Chromium-family browser, headless Brave here): the same page, the same cases, the same figure, reported with the renderer line — vendor, renderer, float readback, and whether the renderer is a software rasterizer. It skips with the reason where there is no Chromium-family browser or no WebGL2 with float readback. The planted-fault run stays here; its control runs on Chrome. `known.js` there holds any case that fails on Chrome for want of a fix (empty at the first run).

First run 2026-12-12, M5 Pro, Brave 159.1.101.63 (Chromium 159): renderer `ANGLE (Apple, ANGLE Metal Renderer: Apple M5 Pro, Unspecified Version)`, vendor `Google Inc. (Apple)`, WebGL 2.0 (OpenGL ES 3.0 Chromium), float readback yes, **not** a software rasterizer — headless Brave with the driver's `GPU_FLAGS` (`--headless`, no `--disable-gpu`) reaches Apple's GPU through Metal, the same silicon the sleepy run above uses, so this is a statement about the Chrome engine, not about another GPU. All 9 cases within the figure, alpha exactly 1, no tie flip on the piecewise-constant cases, no `known` records. Command (sandbox off):

```sh
perl scripts/guide-trial/with-timeout.pl 400 node --test scripts/host-conformance/gpu/prerelease/gpu-chrome.prerelease.js
```

Per-case worst difference on Chrome (with the WebKit worst of 2026-12-07 above): noise-64 1.8e-5 (1.8e-5), lens-64 6e-8 (under 5e-7), chart-64 6.4e-5 (6.4e-5), swirl-150 0 (0), bulge-150 0 (0), domain-warp-132x90 2.18e-4 (2.2e-4), domain-warp-stress 5.181e-3 under its 1e-2 override (5.181e-3), coverage-64x48 2.7e-7 (under 1e-6), swirl-74 0 (0). The stress case's worst lands on the same pixel (129, 71) with the same value the 2026-12-07 run and the JS kit recorded: the overshoot is the shader's f32 math, reproduced on a second engine, not the browser's.

For an agent debugging "the picture is wrong in Chrome": a case within the figure here means the shader agrees with the interpreter on this Chrome host. A case that fails here but passes on WebKit is reported with its worst difference, pixel and param set, and is what to debug; `known.js` holds it until its leaf fixes it. Where headless Chromium falls back to SwiftShader the run says `software rasterizer yes` and is still a conformance result for the shader's math, not a statement about any GPU.

## Tests

`test/lib.test.js` (in `npm test`): the page builder, the readback bytes, the cases' arguments, and that each fault names one site. `prerelease/gpu-parity.prerelease.js` (`npm run test:prerelease`, or the file alone; about 90 s of CPU, nearly all the interpreter computing the references): `check`'s cases within the figure and the fault run; it skips with the reason where sleepy (or `wb`) is not available. The same cases on the Chrome engine live in [scripts/host-conformance/gpu/](../host-conformance/gpu/) (above).

## Traps

- **`sleepy query` fails with `launchservicesd` or `sandbox_extension_issue_mach`** → run the call with the sandbox off (`project/agents/harness.md`); the CLI prints the same advice. (confirmed 2026-12-07)
- **A `--set` is refused** → the param must be a `param(<number>, in: ...)` literal in the file, written inside the range (`wb gpu` reports the write-back's code, H011 or H012). (confirmed 2026-12-07)
- **A planted fault throws "in the emitted text 0 times"** → the emitter's text changed (a name, a spacing); update the site in `cases.js` from `wb gpu examples/fields-live/fields.bench --grid 8`. (confirmed 2026-12-07)
