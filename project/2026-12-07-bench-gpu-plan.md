# Plan: bench-gpu, `gpu` lambdas to GLSL, held to the interpreter

*2026-12-07 (written 2026-12-06), session 60, leaf `4Czla0` (plan60b), under `Osq4lu`. A plan; nothing here is built. Inputs: [the Rust core plan](2026-12-04-rust-core-migration-plan.md) ("Views and the GPU", the size rulings, "Order, and why"), [the Bench IR design](2026-12-04-bench-ir-design.md) ("Needs", "The GPU and traps"), [the bench-wasm design](2026-12-05-bench-wasm-design.md) (section 2, "Shared with the C backend: yes. With the GPU: no."), [the foundations](2026-12-04-bench-language-foundations.md) (call 3, the GPU's guarantee), [the native-definitions design](2026-12-04-bench-native-definitions-design.md) (§2.8 rule 7), [the pressure ladder](2026-12-01-post-slice-pressure-ladder.md) (rung 8, WebGL2 first), `kit/bench/MODULES.md` (`[decide.gpu]`, `[builder.lambda]`, `[param.*]`), `kit/bench/VIEWS.md` (`[node.reserved]`), `kit/bench/LANGUAGE.md` (`[types.table]`, `[num.*]`, `[decide.vectors-f32]`), the READMEs of `crates/bench-ir`, `crates/bench-lir`, `crates/wb-abi`, `crates/wb-wasm`, `crates/wb-ui` and `web/`, `crates/bench-ir/src/needs.rs`, and the JS reference: `kit/lir`, `kit/emit/glsl`, `kit/dialects/fields`, `kit/harness`, `scripts/shader-diff`.*

## The short version

- **A GPU LIR of its own, in `crates/bench-gpu`**, as the bench-wasm design already ruled: structured, typed, expression trees (not three-address), with `f32`, `int` (i32), `u32`, `bool`, `vec2f` to `vec4f`, structs and fixed arrays, and no memory, heap, budgets or traps. kit/lir's successor, plus integer arithmetic. bench-lir (the memory LIR under bench-wasm) is not reused.
- **`gpu` is a word on a function type**, `gpu (<P>) -> <R>`, allowed wherever a function type is written. A lambda that flows into such a place is checked from the IR's summed needs (`needs_of` on its lifted function, which already exists) and then by bench-gpu's lowering, which refuses with R codes. The checker cannot call the IR (bench-ir depends on bench-check), so the check runs where the render check runs, and its findings join the run's report.
- **A capture is a uniform.** Lowering already lifts a lambda to a function whose leading parameters are its captures. On the GPU those parameters become uniforms and the rest are the pixel's inputs. A captured top-level `Param` reads the current value, so a slider drag changes uniform words and never recompiles the shader.
- **A view shows a `gpu` lambda through the reserved `surface` node** (VIEWS.md `[node.reserved]`). The core turns it into a `<canvas>` patch plus GPU requests in the frame. `web/gpu.js` compiles, sets uniforms, draws and reads back when the core asks. It holds no workbench word.
- **Traps cannot reach a GPU** (Ben's call 3: agree within a tolerance, or be refused). A `gpu` lambda uses the wrapping operators (`+%`, `*%`), and a trapping operation is allowed only where a small proof pass shows it cannot trap: a loop index into a list it bounds, a constant non-zero divisor, a float made whole by `floor` and clamped into a ranged type before `int(...)`. Everything else is refused, and the fix-it names the way out.
- **Testing without a GPU:** `cargo test` holds the lowering to the IR interpreter **bit for bit**, through a test-only GPU-LIR interpreter (f32 rounding at every operation, Bench's own math). GLSL text is held by goldens. The GPU itself is reached only by the browser parity script (sleepy, headless WebKit on the Apple GPU), which runs in the prerelease suite and at a slice's close.
- **Parity:** the IR interpreter is the reference. The readback must be within **1e-3 per color component**, the kit's one GLSL figure (measured in M2, today declared by the fields Dialect's target), and a case may override it only with a stated reason. The comparison is Rust code. The script only drives the browser.
- **First slice:** `swirl` (fields' uv-remaps) as Bench, through the GPU LIR and GLSL, shown in the page and parity-checked. It needs only scalars, `vec2f`, `if`, a helper call, Bench's own math and three scalar uniforms.
- **Serves beyond the founding examples:** Lens Bench's per-pixel view (a test chart seen through the lens, each pixel tracing a ray through `[Surface max 16]` captured as a uniform array). It forces records, bounded lists and loops as uniforms, which fields never needs. The spectral path tracer (rung 8: accumulation, multi-pass) comes later and is out of scope here.
- **Size:** bench-gpu links into the one wasm module. Estimate: +60 to 200 KB gzipped, on a core at 1,930,213 bytes (`crates/wb-wasm/SIZE`). That probably takes the core past the ~2 MB line Ben set for revisiting. A question for Ben (below).

## What exists, and what the brief assumed

- **"The LIR (integer arithmetic added)"** meant kit/lir's successor: kit/lir had `i32` comparisons only. The Rust `bench-lir` is a different thing: the memory LIR under bench-wasm, with linear memory, reference counts, a status protocol and budgets. It already has full integer arithmetic. The bench-wasm design ruled that the GPU does **not** share it, since folding the GPU in "would give the memory LIR a second, heap-free profile for no gain". So bench-gpu holds its own GPU LIR, and "integer arithmetic added" means the GPU LIR has what kit/lir lacked: `int` and `u32` arithmetic, bit operations and conversions.
- **The gpu slot check is half built.** `bench_ir::needs_of(&program, func)` sums `f64 heap text loop recursion trap` through calls, with spans and `via`. `refused(&needs, &granted)` exists, and a test (`crates/bench-ir/tests/it/lower_hof.rs`, `needs_of_a_lambda_see_through_the_functions_it_calls`) already asks the gpu slot's question of a lifted lambda. Not built: the parser's `gpu` word, the type, finding the lambdas that flow into a `gpu` place, and the subset beyond needs.
- **A bug the check will meet:** `needs.rs` gives every vector type the `f64` need (`Ty::Float(F64) | Ty::Vec(_)`), `vec2f` to `vec4f` included. Those are `f32` vectors (`[decide.vectors-f32]`), so a correct `gpu` lambda would be refused. The `word` leaf fixes it, red test first.
- **`[decide.gpu]` is provisional** ("until the GPU leaf checks it"). It lists the subset but says nothing about traps, conversions, uniforms or params. `crates/bench-check/tests/it/coverage_modules.rs` has `PENDING = ["decide.gpu"]`.
- **`Param<T>` is `Param<f64>` or `Param<int>`** (`[param.type]`). A shader knob is then an `f64` (decision 4).
- **Bench has no `fract`, `mix`, `smoothstep`, `clamp` (plain, not ranged) or floored `mod`** (`[num.math-fns]`). The fields sketches use all of them. kit/lir's float `%` refusal (R006) carries over, since Bench's `%` truncates as JavaScript's does (`[num.div-rem-pow]`).
- **`int(<float>)` traps** unless the value is whole and in range (`[num.convert]`), and there is no non-trapping conversion. Shaders use one constantly (a hash cell, a palette index).
- **The `surface` node is reserved for this leaf** (VIEWS.md `[node.reserved]`). The `image` node is parked in the backlog (2026-12-06 "The image node").
- **The core size** is 1,930,213 bytes gzipped in `crates/wb-wasm/SIZE` (the brief said 1.99 MB; the file is the record).
- **Diagnostic letters:** `R` is free in Rust, so kit/lir's R001 to R006 can keep their numbers. kit/lir's verifier letter `W` cannot carry over, because `W` is VIEWS' (`W007`). The GPU LIR verifier takes an unused letter (decision 12).

## Architecture

```
.bench text ─▶ bench-syntax (`gpu` word) ─▶ bench-check (gpu function type; records each place a lambda meets a gpu type)
            ─▶ bench-ir lower (lambda lifted: captures first) ─▶ gpu slot check: needs_of + bench-gpu lowering refusals
            ─▶ bench-gpu: GPU LIR (verified) ─▶ GLSL ES 3.00 text + line map + uniform table
                                                   │
 a view's render returns surface(...) ─▶ wb-ui reads it ─▶ uniform words from the captured values
                                                   │
 output frame: <canvas> patch, GPU program (once), GPU draw (per change), GPU read (on request)
                                                   │
 web/gpu.js: compile, set uniforms by the table, draw a full-screen triangle, read back RGBA32F ─▶ gpu answer export
```

The IR interpreter is the reference everywhere: the parity script, the pixel debugger and the test-only GPU-LIR interpreter all compare with it.

## Decisions

Each one lists the options, a recommendation, and when the other option would be right. Unless marked for Ben, each is taken here, or left to the leaf named.

### 1. The GPU IR

| Option | For | Against |
|---|---|---|
| **A. A GPU LIR in bench-gpu, expression trees** (recommended) | already ruled by the bench-wasm design; kit/lir's shape, which served M2; makes explicit what GLSL cannot leave implicit (legal names, uniforms, struct and array forms, the order of helpers, guarded spellings); a later WGSL emitter reads the same LIR (the plan's "WGSL when compute") | a third IR to keep verified |
| B. GLSL straight from Bench IR | least code | every explicit rule mixes into the printer; a WGSL emitter would repeat them; no verifier between the subset and the text |
| C. bench-lir with a heap-free profile | one LIR | ruled out by the bench-wasm design: memory, statuses and budgets are all wrong for a shader |

**Expression trees, not three-address:** GLSL compilers do their own SSA, and readable GLSL keeps the line map close to the author's lines, which helps both the debugger and a driver's error log. **When B would be right:** if WGSL were never coming and the subset stayed tiny.

### 2. The `gpu` word, and where it stands

`gpu (<P>) -> <R>` is a function type with the word in front (MODULES.md `[builder.lambda]` already writes it). **Recommended: allowed wherever a function type is written**: a builder field, a record or union case field (the `surface` node holds one), a function parameter. A `gpu` function may be passed where a plain function is wanted, since it runs on the CPU too. A plain function value into a `gpu` place is checked there. Specialization means the check is per lifted function: each lambda literal, and each named function passed by name, that flows into a `gpu` place.

Passed over: only builder fields (the `surface` node needs it in a union case, and a helper taking a shader function needs it on a parameter); an attribute on the lambda (`gpu (uv) => …`), which puts the target on the value instead of the slot, against §2.8 rule 7 ("a slot that must lower to the GPU says so in its type").

### 3. The subset, and traps

The target grants no need (IR design, "Needs": the GPU grants none of `f64 heap text loop recursion trap`). What follows from that, as `[decide.gpu]` will say it:

- **Types:** `f32`, `int`, `u32`, `bool`, `vec2f` to `vec4f`, and records, tuples, enums, **non-recursive** unions and optionals built from them (as GLSL structs, an `int` tag, a `bool` present flag), and `[<T> max <n>]` (a fixed array and a count). Refused: `f64` (but see decision 4), `vec2` to `vec4` (f64 vectors), strings, `Char`, maps, sets, `Bytes`, unbounded lists, recursive types, failure. `u8`, `u16`, `i16`: **refused in slice 1**. Emulating them by masking is possible later if a workbench asks.
- **Control:** `if`, `match`, `for` over a range or a list with `max`, `break`, `continue`, `return`, calls of functions that obey the same rules. No `while` or `loop` (the `loop` need), no recursion.
- **Traps.** Every operation that can trap is refused **unless proven**. The fix-it names the alternative: `+%`, `-%` or `*%` for `+`, `-`, `*` on integers; an index from a loop that bounds it; a constant divisor. The proof pass is bench-gpu's (IR design, "The GPU and traps"). It proves, first: `<xs>[<i>]` inside `for <i> in 0 ..< <xs>.count` (or `<xs>` of `max n` with `<i>` counting below `n`); integer `/` and `%` by a non-zero constant (and not `-1` for a signed type); `int(<x>)` and `u32(<x>)` where `<x>` is whole by construction (`floor`, `ceil`, `trunc`, a `round…`) and its range is known from a ranged type (`.clamped()` into `f32 in <lo>...<hi>`, `[range.*]`). Ranged `int` arithmetic is proven when the interval fits.
- **Float to integer.** Taken here: **the floor-then-clamp route above, with no new syntax.** It is a proof the pass can make, and its NaN case is defined (`.clamped()` of `nan` gives `<lo>`, `[settle.clamped]`). Passed over: a new non-trapping conversion spelling (a language addition, so a taste call for Ben); refusing every conversion, which would force a hash to be written on floats and changes domain-warp's pictures. **If the dogfood finds the route too heavy, the new spelling goes to Ben** (question 3).

The int `+` refusal is the IR design's own proposal, "worth Ben's glance" there and never ruled on its own. It follows from his call 3, so it is taken here and reported, not asked.

### 4. What becomes a uniform, and params

**A capture is a uniform** (recommended). The lifted function's capture parameters become uniforms named for the capture. Its own parameters are the pixel's inputs, filled by the generated `main`. A record or list capture is a uniform struct or array, and the uniform table flattens it to leaf names (`u_lens.surf[3].c`) with a type and a word offset each, so `web/gpu.js` sets them by a generic rule. Why: no new concept, it is exactly how lowering already treats captures, and it covers both a builder's lambda reading a top-level param and a view's lambda capturing the state's time.

**Params are `f64`** (`Param<f64>`, `Param<int>`). Two options:

| Option | For | Against |
|---|---|---|
| **A. `f32(<p>.value)` of a captured `Param<f64>` is the one `f64` a `gpu` lambda may hold, narrowed at upload** (recommended) | kit/lir's own rule ("a uniform declared f32 with host f64, rounded at upload"); the narrowing is written where it happens; the language does not change | one special case in the check |
| B. Add `Param<f32>` to `[param.type]` | typed, no special case | a language change; `let k = param(2.4, …)` infers `f64`, so authors must annotate every shader param |

The needs check then accepts that one form: its `f64` need is dropped when the `f64` is a `Param<f64>` read narrowed on the spot. An `int` param is an `int` uniform. Uniform limits: GLSL ES 3.00 promises 224 `vec4` slots in a fragment shader. A capture that needs more is refused with its own code. A uniform buffer or a texture is later work.

### 5. How a view shows a `gpu` lambda: the `surface` node

`surface(<f>: gpu (<P>) -> vec4f or vec3f, <attrs>)` is a new case of `Node` in `kit/bench/packages/view/view.bench`. Its function value reaches wb-ui as a `Val::Func` (a lambda and its captures, which is the same on every engine), so the reader gets the lambda's identity (which lifted function) and the captured values (the uniform words). The program is cached by (build, lifted function), so only a new build recompiles.

**The pixel's input** is open for the `spec` leaf:

- (a) the unit square, y up, sampled at the pixel center (`gl_FragCoord.xy / resolution`): GL's own, fields' and kit/harness's convention, so nothing flips;
- (b) the unit square, y down, as an unframed view's default (`[land.y]`);
- (c) **the pixel center in the surface's frame** (`-> Node @ <F>` and an `Extent`, y as the extent says, `[frame.decl]`, `[land.y]`): **recommended**. It is the views' own rule, it gives Lens Bench millimeters on the sensor and a plot its data units, and fields declares a y-up unit frame.

**Resolution:** the surface's box size times the device pixel ratio, from the `RESIZE` the page already sends for a marked box, unless the node fixes a size. Parity runs at fixed recorded grids (150 and 74 px for the uv-remaps, which avoid ties; kit/harness "Why grids avoid ties").

The `surface` node is not an author's canvas: the tag table still refuses `canvas` (`[node.tags]`).

> **Built 2026-12-07 (leaf `mgp1Vd`), with these departures.** Option (c) is built as a second `main` of the same shader (`emit_framed`: `wb_frame` beside `wb_resolution`, both appended to the table by the host). The node's function is `gpu (vec2f) -> vec4f` (the draft says `vec3f`; fields' pixel is `vec4f`, and a `Node` case has one type: the `spec` leaf chooses). Resolution is device pixels: `web/dom.js` reports a marked `canvas`'s size in device pixels (`devicePixelContentBoxSize`, else CSS size times the ratio), so the `RESIZE` carries the grid and the wire is unchanged. A surface in a framed view is lifted into a pixel layer (above the geometry, not in its sibling order) and takes no gestures yet. The shader is found by the lambda's file and expression among `lower_gpu_slots`'s slots, so a lambda passed from a Program's builder field (`surface(p.pixel, ...)`) is found the same way; fields' view uses a view lambda over `f32` locals instead, because a slider's `bind` target must be `p.<field>.value` (`A082` refuses a top-level param), so the three params became builder fields. `A032` is relaxed for the `view` package's `Node` only.

### 6. A GPU job and its readback across the ABI

| Option | For | Against |
|---|---|---|
| **A. Requests in the frame, answered by an export** (recommended) | the pattern `MEASURE` already set (`Request::Measure` out, the `measured` call back); frames stay flat values; the page never knows what a uniform means | a `VERSION` bump and a new export |
| B. Patches with properties on the canvas node | no new request kind | shader text and uniform words are not DOM; readback has no home |
| C. The core owns WebGL through imports | no requests | the core would call the browser synchronously from a worker, and it moves browser branches into Rust |

Shape: **`GpuProgram`** (an id, the GLSL text, the uniform table), sent once per program and again after a core restart. **`GpuDraw`** (program id, the canvas node id, width and height, uniform words), sent when a surface's inputs changed. **`GpuRead`** (a draw tag), sent when the core wants pixels: parity, or the pixel debugger. The page answers through one new export with either `RGBA32F` pixels or the compile and link log. The core maps a log's line through the line map into a diagnostic. That should never happen, since the LIR is verified, so it is reported as a kit bug. Display renders to the canvas (RGBA8). A read renders the same draw to an `RGBA32F` framebuffer (`EXT_color_buffer_float`, which the M2 harness relies on) and reads floats.

Frames from the run worker's live views already reach the main thread, where `dom.js` applies them. `gpu.js` runs there too, beside the canvas, and its answers go back to the live views' instance as `livemeasured` does. Nothing needs OffscreenCanvas.

> **As built (2026-12-07, abi62).** `GpuProgram` is `(id, glsl, table)` where the table is an encoded `wb_abi::GpuTable`: for each uniform its name, its type (`gpu_type` F32, I32 or U32), its size (1 to 4) and its length (1 for a scalar or vector, more for an array); a draw's words are those uniforms' bits in table order. `GpuDraw` is `(program, node, width, height, words)`. `GpuRead` is `(node, tag)`: it repeats the last draw to that node (a draw with no canvas is still kept, so a parity read needs none) and the answer, a `wb_abi::GpuAnswer` through the export `live_gpu_answered`, names `tag`; a program that does not build is answered under its id as `COMPILE_FAILED` at once, checked on a canvas that is never shown. The export only decodes and takes the bytes: mapping a log's line to a finding is the GPU leaf's. `scripts/gpu-smoke/` ran a fixture program in a real WebKit WebGL2 and read the expected floats.


### 7. Math, and what GLSL leaves undefined

Bench's math gives the same bits on every CPU backend (`[num.math-bits]`). On the GPU the driver's `sin`, `pow` and the rest are used, held to the tolerance (call 3). Where GLSL leaves undefined what Bench defines (`pow` with a negative base, `sqrt` of a negative number, `atan2(0, 0)`, `smoothstep` with `e0 >= e1`, shifts past the width, `clamp` with `lo > hi`), **the emitter writes a guarded spelling with Bench's meaning** (`wb_pow`, a masked shift count). kit/lir left these as known edges, but under call 3 an undefined result is an unrefused disagreement. NaN stays best effort (`isnan` is not reliable in GLSL ES 3.00), and the docs say so. Float `%` stays refused (R006: no cheap exact form in GLSL).

**The missing shading helpers** (`fract`, `mix`, `smoothstep`, `clamp` to bounds, floored `pmod`, and fields' `vnoise`, `fbm`, `ihash`) go in **a kit package written in Bench** (working name `shade`, under `kit/bench/packages/`). They are not new core functions in LANGUAGE.md and not a fields-only library: the virtual camera and a plotter want them too (serve more than the founding examples), and a package adds no language surface. `ihash` becomes `u32` Bench code (`*%`, `^`, `>>`), so the fields intrinsic table does not port at all. The emitter may later map a helper to a GLSL built-in as an optimization. R003 ("no spelling") narrows to a core function with no GLSL form.

### 8. Testing without a GPU

- **Fast, in `cargo test` (every commit):** lowering's rules and refusals; the GPU LIR verifier (one broken program per verifier code); GLSL goldens with their line maps; and **parity of the lowering by a test-only GPU-LIR interpreter** against the IR interpreter, bit for bit (both round to `f32` at each operation and call the same bench-math functions), over the fields sketches at small grids and generated scalar programs. The interpreter sits behind a cargo feature or `cfg(test)`, so it adds nothing to the wasm.
- **Fast, in `node --test web/`:** `gpu.js` against a recording fake WebGL2 context (kit/harness's `sampler.test.js` did this): compile, uniform calls by the table, the draw, the read path, the failure answer.
- **The real GPU, prerelease and at a slice's close:** the browser parity script through sleepy (headless WebKit, the Apple GPU). It needs the sandbox off. Where sleepy is absent it skips with the reason, as shader-diff's prerelease test does.

There is no shader validator to add: zero crates (naga was weighed and parked for WGSL), and none is installed.

### 9. Parity

`scripts/gpu-parity/` (from shader-diff) is the thin driver. A `wb` verb (in wb-commands; working name `wb gpu`) prints, for a `.bench` file, a surface and a grid: the GLSL, the line map, the uniform table and words, and the IR interpreter's reference pixels. Given a readback file, it compares. A small page loads the real `web/gpu.js` in sleepy, runs the job and returns the floats. **The comparison is bench-gpu library code** (worst difference, its pixel, and the `return` the interpreter took for it, located in the author's text and in the GLSL by the line map: kit/harness's `at`). **The figure is one kit constant**, 1e-3 per component, with the M2 findings as its evidence. A case's override carries a reason or is refused (Ben's M2 ruling, kept). A small **planted-fault run** ports kit/harness's idea (an operator swap, a nudged constant, a swizzle, a dropped rounding in the emitted text) to show the figure catches them.

Passed over: driving the whole bundle page for parity (heavier, and the page's display path is covered by the `surface` leaf's screenshot); comparing in the script's JavaScript (a decision in an adapter).

### 10. WebGL2 or WebGPU

**Decided:** WebGL2 and GLSL ES 3.00 first (Ben, 2026-12-03, the ladder's rung 8; the core plan's "GLSL first, WGSL when a workbench needs compute"). The GPU LIR keeps WGSL possible: no GLSL-only idiom lives in the LIR.

### 11. The pixel debugger

"Steps a pixel's CPU form": **the IR interpreter's trace** (`Interp::with_tracer`) of the lifted function, run with the same captured values and the pixel's input. That is the reference, and its spans are the author's. bench-gpu gives a library call for one pixel's trace, plus the GPU's value for that pixel by a one-pixel `GpuRead`, so a person sees CPU beside GPU. `wb gpu --pixel <i>,<j>` prints it. **The page's debugger UI belongs to `ZmcE7w`** (the wb-core page leaf, planned now by plan60a); this plan gives it the call and the readback.

### 12. Codes

GPU refusals keep kit/lir's letter and numbers where the meaning carries over: **R001** an `f64` the kernel depends on (other than decision 4's narrowed param), **R002** a value or statement with no form on the GPU, **R003** a core function with no GLSL form, **R004** recursion (or a helper missing), **R005** a uniform the program does not declare (an internal error now, since captures are the uniforms, so R005 may retire), **R006** float `%`. New codes follow from R007: a trapping operation not proven safe, a capture past the uniform limit, an unsupported integer width. The needs-based findings use the same R codes, with spans and `via`. The GPU LIR verifier takes an unused letter, chosen by the `lir` leaf after checking `grep` over `crates/` (kit/lir's `W` is taken by VIEWS).

### 13. Size, and whether bench-gpu could load separately (question 1 for Ben)

bench-gpu holds the GPU LIR, the lowering, the proof pass, the verifier and the GLSL emitter, perhaps 4,000 to 6,000 lines. The compiled engine came in at four times its design estimate, so the honest estimate is +60 to 200 KB gzipped. The slice-1 `surface` leaf measures it. Options:

- **(1) Link it into the one module** (recommended now): the core plan's ruling (one module; revisit past ~2 MB).
- (2) The split Ben named himself: the editor core's instance without the emitter, the run worker's with it. The gpu slot check's needs pass lives in bench-ir, which both already link, so the emitter only ever runs where views render. This is the cleanest seam if the core must shrink.
- (3) A separate lazily fetched GPU module: poor. It would need the IR in its own memory, and the IR has no serialized form (by design), so it would carry a second front end.

## Order, and why

1. **In parallel, disjoint by files:** `spec` (the spec text, Opus), `word` (the parser word, the type and the slot check), `lir` (bench-gpu itself) and `abi` (the frame and `web/gpu.js`). Each restates the decisions above, so none waits on another's text.
2. **Slice 1 end to end:** `surface` (the node, the glue and swirl in the page) and `parity` (the script, with swirl within tolerance), once `word`, `lir` and `abi` land. `shade` runs beside them.
3. **The dogfood**, before the subset is frozen and before records, lists and the proof pass are built (AGENTS.md: dogfood before locking in). Its findings may change `spec` and the leaves after it.
4. **The rest of the subset:** `aggregates` (structs, arrays and uniforms of them) and `proof` (the trap proofs and guarded spellings), in parallel.
5. **The contracts:** `fields` (every sketch within tolerance) and `lens` (the non-founding per-pixel view), then `debugger`.
6. **`close`:** `[decide.gpu]` final, its two coverage tests, every refusal's test, the size recorded, the findings doc.

## The dogfood point

After slice 1, when a person can write a `gpu` lambda, see it in the page and have it checked, and before `[decide.gpu]` is frozen. Blind legs (Sonnet, at least one more Sonnet, and at least one Haiku; never Opus) get START.md, API.md, LANGUAGE.md, MODULES.md, VIEWS.md, the task, the rules and a `check.sh` (`wb check` and `wb gpu` on their file). Three tasks, described in words with placeholders, never as code: a fields-style texture sketch from a description; **Lens Bench's per-pixel view** (non-founding, non-game); and a non-game plot (a function of two variables shown as color bands, with sliders). Each leg reports per component: the `gpu` word, the subset's refusals and fix-its, wrapping operators, float-to-int, params as uniforms, the `surface` node and its pixel convention, the shading package. Read as design research ([dogfooding.md](dogfooding.md)): the behaviors wanted, the options for each, then converge.

## Questions for Ben

1. **Size** (decision 13): when slice 1 measures bench-gpu, the core will likely pass ~2 MB. Accept the one module (recommended now), or make the editor/run split when bench-gpu lands?
2. **Images in `gpu` lambdas are parked.** Bench has no image value, and the `image` node is in the backlog. So fields' image params (`sample`, `imageSize`) and the image half of the coverage sketch are not in this plan. Reopen it when the `image` node lands or a workbench needs a texture (the path tracer's accumulation will). Does fields' gallery entry need them first?
3. **Conditional:** if the dogfood finds floor-then-clamp-then-convert too heavy for float-to-int, a new non-trapping conversion spelling is a language taste call (decision 3).

## Out of scope, parked

- Images and samplers (question 2); multi-pass rendering, accumulation and render targets (rung 8); WGSL and compute (the core plan); a uniform buffer or texture for captures past the uniform limit; `u8`, `u16` and `i16` on the GPU; running a `gpu` lambda as a CPU fallback when the GPU refuses (a refusal is a diagnostic, as today); the page debugger's UI (`ZmcE7w`). The `close` leaf files the parked items in `project/backlog.md`, each with what would un-park it.

## Import

Not imported (the brief said not to). At import: `job import project/2026-12-07-bench-gpu-plan.md --parent 4Czla0`. Then the tracker is the plan. `4Czla0`'s three criteria are restated on `close`, so they are checked there.

```yaml
tasks:
  - title: "decide.gpu and the surface node, drafted as spec text for the dogfood"
    ref: spec
    desc: |
      Why: bench-gpu (4Czla0) turns `gpu` lambdas into GLSL shaders, so that fields (founding) and any per-pixel view lower to a backend rather than run as JavaScript (AGENTS.md "No lasting JavaScript escape hatch"). The blind dogfood legs will learn the `gpu` word, its subset, params as uniforms and the `surface` node from the kit's own docs, so those docs have to say it before the legs run. MODULES.md's `[decide.gpu]` is provisional and says nothing about traps, conversions, uniforms or params; VIEWS.md only reserves `surface`.

      What: draft spec text, marked as a draft until the dogfood converges: `[decide.gpu]` in kit/bench/MODULES.md (the word wherever a function type is written; the subset; traps refused unless proven, with the fix-its; float to int by floor, then `.clamped()` into a ranged type, then `int(...)`; a capture is a uniform; `f32(<p>.value)` of a captured `Param<f64>` as the one allowed f64), a `surface` entry in kit/bench/VIEWS.md replacing the reservation (the node's shape, the pixel's input, resolution, what it is not), the shading package's entry in kit/API.md, and START.md's one line pointing at them. Settle the pixel's input: the plan recommends the pixel center in the surface's frame (option c).

      Already decided (project/2026-12-07-bench-gpu-plan.md, decisions 2 to 7): the word stands on function types anywhere; the subset (decision 3); captures are uniforms (decision 4); WebGL2 first (Ben, 2026-12-03). Ben's call 3 (foundations): the GPU agrees within a stated tolerance or the program is refused, so nothing that traps on the CPU may wrap or clamp silently on the GPU.

      Seams: doc files only (kit/bench/MODULES.md, VIEWS.md, LANGUAGE.md if a cross-reference is needed, kit/API.md, kit/START.md). The builders of `word`, `lir`, `abi` and `surface` work from the plan's decisions in parallel; where this text departs from them, say so in the report so the main thread can carry it.

      Rules: placeholders, never examples (`<field>`-style snippets; made-up names get copied); American English. Name a workbench beyond the founding three in the text (Lens Bench's per-pixel view).

      Out of scope: code; the final wording (the `close` leaf drops "draft" after the dogfood).

      Tier: Opus design.
    criteria:
      - "MODULES.md `[decide.gpu]`, VIEWS.md's `surface` entry and kit/API.md's shading-package entry exist as marked drafts covering every point in the leaf's What, reviewed against the plan's decisions 2 to 7 with any departure listed in the report"
      - "The pixel-input choice is recorded with the options passed over, in the spec text and the report"

  - title: "The gpu word, the gpu function type and the slot check from summed needs"
    ref: word
    desc: |
      Why: design §2.8 rule 7 (project/2026-12-04-bench-native-definitions-design.md) says a slot that must lower to the GPU says so in its type, `gpu (<P>) -> <R>`, and the checker refuses a lambda for it from the summed needs, before lowering. Today the parser has no `gpu` word (crates/bench-check/README.md, "Not built"), and `crates/bench-check/tests/it/coverage_modules.rs` lists `decide.gpu` as PENDING.

      What: bench-syntax parses `gpu` before a function type, wherever a function type may be written. bench-check carries it on the type: a `gpu` function goes where a plain one is wanted, and a plain function value into a `gpu` place is checked there. It records each lambda literal or function name that flows into a `gpu` place. After IR lowering, a slot check finds each one's lifted function (lowering lifts lambdas with captures as leading parameters), calls `bench_ir::needs_of`, and refuses with R codes, spans and the `via` chain. It grants nothing except the one narrowed param read (below). Findings join the run's report as the render check's do. Fix first, red test first: `crates/bench-ir/src/needs.rs` gives every `Ty::Vec` the f64 need, `vec2f` to `vec4f` included. Also write swirl (kit/dialects/fields/programs/uv-remaps.js) as Bench in `examples/fields-live/fields.bench`: a small fields language whose Program holds a `gpu` pixel lambda and reads its params as captured top-level `Param`s. The `surface` leaf adds its view.

      Already decided (project/2026-12-07-bench-gpu-plan.md, decisions 2 to 4 and 12): the word's places; the GPU grants no need; the only f64 allowed is `f32(<p>.value)` of a captured `Param<f64>`, narrowed at upload; codes R001 (f64), R002 (no form: strings, maps, unbounded lists, recursive types, failure, `u8`/`u16`/`i16`), R004 (recursion), R007 and up for new ones (a trapping operation not proven safe, with the fix-it naming `+%`, `-%`, `*%`). The checker cannot call bench-ir (bench-ir depends on bench-check), so the check lives on the IR side (next to `needs.rs`, or in a module the pipeline calls).

      Seams: crates/bench-syntax, crates/bench-check (type, side table, coverage_modules.rs stays PENDING for decide.gpu until `close`), crates/bench-ir (needs.rs, the lambda-to-lifted-function map), the pipeline that gathers findings (crates/wb-run or wb-core, wherever the render check's findings join). Not crates/bench-gpu (the `lir` leaf owns it). The proof pass that admits some trapping operations is the `proof` leaf's; here every trapping operation is refused.

      Open (the builder's call): how the checker's side table names a site (span or node id), as long as lowering can map it to the lifted FuncId. Whether a `gpu` function type prints as `gpu (…) -> …` in diagnostics (it should).

      Serves beyond the founding examples: Lens Bench's per-pixel view will hand a `[Surface max 16]` capture through the same check.

      Tier: Sonnet build.
    criteria:
      - "Tests in bench-syntax and bench-check: `gpu` parses before a function type in a builder field, a union case field and a parameter, and a gpu function passes where a plain one is wanted"
      - "Tests: a lambda into a gpu place that uses an f64, a string, a while, recursion or an int `+` (directly and three calls down) is refused with its R code, its span and the via chain; the same lambda with `+%` and f32 passes; vec2f no longer carries the f64 need (red first)"
      - "examples/fields-live/fields.bench checks clean with swirl's pixel lambda in a gpu slot, shown by `wb check`"

  - title: "crates/bench-gpu: the GPU LIR, lowering from Bench IR, verifier and GLSL ES 3.00 with a line map"
    ref: lir
    desc: |
      Why: the GPU path's core. The bench-wasm design ruled that the GPU does not share the memory LIR (bench-lir): a shader has no heap, no traps, no budgets and no f64 (project/2026-12-05-bench-wasm-design.md, section 2). kit/lir and kit/emit/glsl are the JS reference: port their decisions, not their code.

      What: a new crate, crates/bench-gpu (zero crates, builds for wasm32-unknown-unknown, no I/O). (1) A GPU LIR: structured, typed expression trees (not three-address) over `f32`, `int` (i32), `u32`, `bool`, `vec2f` to `vec4f`; `let`, `set`, `if`, `for` over a range, `break`, `continue`, `return`, calls of helpers listed callee first; every node keeps its Bench span. (2) Lowering from Bench IR for slice 1's subset: given a lifted lambda (captures first) and its callees, captures become uniforms and the remaining parameters the pixel's inputs. Integer arithmetic: the wrapping operators, bit operations (shift counts masked to the width, as `[decide.shift]` says), conversions. Bench math core calls go to GLSL built-ins, with guarded spellings where GLSL leaves undefined what Bench defines (`pow` with a negative base, `sqrt` of a negative number, `atan2(0, 0)`). (3) A verifier, run on every lowering; a failure is a kit bug; its codes take an unused letter (check `grep` over crates/; `W` is VIEWS'). (4) A GLSL ES 3.00 fragment emitter: a generated `main` filling the pixel input and writing `vec4` color; legal names (an emitter-owned `wb_` prefix); a line map (each line to its Bench span, or prelude, or scaffold); a uniform table (leaf name, type, count, word offset). (5) A test-only GPU-LIR interpreter (cfg(test) or a cargo feature, so the wasm carries none of it) held bit for bit to `bench_ir::interp` on the same inputs: both round to f32 at each operation and call the same bench-math.

      Already decided (project/2026-12-07-bench-gpu-plan.md, decisions 1, 3, 7, 8, 12): expression trees; refusals R001 to R006 where kit/lir's meaning carries over (R006 float `%` stays refused) and R007 and up for new ones, each a `NotLowered`-style value with a span, never an internal error; no GLSL-only idiom in the LIR, so a WGSL emitter can read it later; WebGL2 first.

      Seams: crates/bench-gpu only, plus the workspace Cargo.toml member line. Reads bench-ir's public API (Program, Function, the type table, the interpreter). Not bench-check, not wb-* (the `word` and `surface` leaves own those). Records, tuples, enums, unions, optionals, `[T max n]` and the proof pass are the `aggregates` and `proof` leaves; here they are refused with R002.

      Test programs: small inline Bench programs lowered through bench-ir (a lambda in `[..].map(...)` lifts as the gpu slot's will, see `crates/bench-ir/tests/it/lower_hof.rs`), plus swirl's pixel and helper written inline.

      Tier: Sonnet build.
    criteria:
      - "Tests: swirl's pixel lambda lowers, verifies and emits GLSL whose text and line map match committed goldens; the uniform table names its three params"
      - "Tests: the GPU-LIR interpreter agrees bit for bit with the IR interpreter on swirl at a 16 by 16 grid over three param sets, and on generated scalar int/u32/f32 programs"
      - "Each R code the crate emits has a test with its code and span, and each verifier code a hand-built broken program"
      - "README.md for the crate (API, the LIR, invariants, codes, Traps) in the house form"

  - title: "GPU requests in the output frame, the gpu answer export and web/gpu.js"
    ref: abi
    desc: |
      Why: the core decides and the page draws (the core plan's "Architecture"). A shader is computed in Rust and only submitted by JavaScript; a renderer may not be JS (AGENTS.md). The frame has no GPU requests yet, and web/ has no gpu.js.

      What: wb-abi gains three requests: GpuProgram (an id, the GLSL text, the uniform table as flat words and strings), GpuDraw (program id, the canvas node id, width, height, uniform words) and GpuRead (a draw tag), with a VERSION bump and web/abi.js regenerated (`cargo run -p wb-abi --example gen_abi > web/abi.js`). wb-wasm gains one export answering a read (RGBA32F pixels) or a failure (the compile and link log), shaped like `measured`. `web/gpu.js` compiles and caches programs by id, sets uniforms by the table's generic rule (`uniform{1,2,3,4}{f,i,ui}v` by type and count), draws a full-screen triangle to the node's canvas, and on a read draws the same job to an RGBA32F framebuffer (`EXT_color_buffer_float`) and reads floats; boot.js routes the requests and the answer (from the live views' frames too, as `livemeasured` does); wb-bundle's module list includes gpu.js.

      Already decided (project/2026-12-07-bench-gpu-plan.md, decision 6): requests in the frame answered by an export, the MEASURE pattern; gpu.js runs on the main thread beside the canvas; no OffscreenCanvas; every branch in web/ is about the browser (crates/wb-bundle/tests/vocabulary.rs greps for workbench words and refuses them).

      Seams: crates/wb-abi, crates/wb-wasm (the export only), web/gpu.js, web/boot.js, web/abi.js (generated), crates/wb-bundle/src/lib.rs. **Conflict risk:** the wb-core page leaf (ZmcE7w, planned by plan60a) also touches wb-abi, boot.js and VERSION; whoever lands second rebases and renumbers. Not wb-ui or bench-gpu: a fixture GLSL text and table stand in for the emitter.

      Tier: Sonnet build.
    criteria:
      - "Tests in wb-abi: the three requests and the answer round-trip, and web_abi_js_is_the_generators_output passes after regeneration"
      - "`node --test web/` covers gpu.js against a recording fake WebGL2 context: compile, each uniform kind by the table, the draw, the float read, and the failure answer with its log"
      - "A sleepy smoke run (sandbox off) of a fixture shader through gpu.js reads back the expected floats, recorded in the report with its command"

  - title: "The surface node: a gpu lambda drawn in the page, swirl first"
    ref: surface
    desc: |
      Why: slice 1's end to end. A view shows GPU pixels through the reserved `surface` node (kit/bench/VIEWS.md `[node.reserved]`), and fields is the founding example that needs it.

      What: `surface` becomes a case of `Node` in kit/bench/packages/view/view.bench, holding a `gpu` function and its attributes. wb-ui reads it: the function value arrives as `Val::Func` (lambda and captures) on every engine; the lambda's lifted function is lowered by bench-gpu, cached by (build, lifted function); the captured values become uniform words by the uniform table. It lowers to a `<canvas>` DomNode in the view's id range, marked so `RESIZE` reports its size, and emits GpuProgram once and GpuDraw when the inputs change. examples/fields-live/fields.bench gains a view showing swirl through a surface, with its three params as sliders; a slider drag changes uniforms without a recompile. Measure the wasm's gzipped size with bench-gpu linked (`cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, then `gzip -9 -c`), update crates/wb-wasm/SIZE and its README note, and tell the main thread if it passes 2,000,000 bytes (Ben's revisit line; the plan's question 1).

      Already decided (project/2026-12-07-bench-gpu-plan.md, decisions 4 to 6): captures are uniforms; the pixel's input as the `spec` leaf settles it (recommended: the pixel center in the surface's frame); resolution from the box times the device pixel ratio unless the node fixes it; `canvas` stays refused as an author's tag.

      Seams: kit/bench/packages/view/view.bench, crates/wb-ui (read, lower, diff, the GPU requests), crates/wb-run or wb-core where a view's frame is assembled, crates/wb-wasm/SIZE, examples/fields-live/fields.bench (the view only). Uses the `lir` leaf's crate and the `abi` leaf's requests. Not VIEWS.md (the `spec` leaf owns it).

      Tier: Sonnet build.
    blockedBy: [word, lir, abi]
    criteria:
      - "Tests in wb-ui: a surface node lowers to a canvas node plus one GpuProgram and one GpuDraw; a second render with a changed param emits only a GpuDraw with new words; a new build recompiles"
      - "A sleepy screenshot of the bundled page shows swirl drawn by the GPU, and a second after a slider change, both in the report"
      - "crates/wb-wasm/SIZE and its README record the new gzipped size with the command"

  - title: "The browser parity script: GPU readback against the IR interpreter, swirl within tolerance"
    ref: parity
    desc: |
      Why: Ben's call 3 says the GPU agrees within a tolerance the kit states, or the program is refused. Only a real GPU can show it. kit/harness and scripts/shader-diff did this for the JS kit; this is their successor for Bench.

      What: a `wb` verb (crates/wb-commands; working name `wb gpu`) that, for a .bench file, a surface and a grid, prints the GLSL, the line map, the uniform table and words, and the IR interpreter's reference pixels (sampled at pixel centers), and that compares a readback file against them. The comparison is bench-gpu library code: the worst difference, its pixel and param set, and where its color came from (the `return` the interpreter took, located in the Bench text and in the GLSL through the line map, as kit/harness's `at` did). The figure is one kit constant, 1e-3 per color component (measured in M2; project/2026-11-23-m2-findings.md), and alpha must read back exactly 1. A case may override the figure only with a stated reason, or it is refused. scripts/gpu-parity/ is the thin driver: it runs the verb, loads a small page with the real web/gpu.js in sleepy (sandbox off), runs the jobs, and hands the floats back. Ship a planted-fault run (an operator swap, a nudged constant, a swizzle, a dropped rounding in the emitted text) showing the figure catches each, or recording why one escapes. A prerelease test (`scripts/gpu-parity/prerelease/*.prerelease.js`) runs swirl at the recorded grids (150 and 74 px, which avoid ties; kit/harness "Why grids avoid ties") over its param sets, and skips with the reason where sleepy is absent.

      Already decided (project/2026-12-07-bench-gpu-plan.md, decisions 8 and 9): the IR interpreter is the reference; the comparison is Rust, the script only drives; one figure per target, overrides with reasons (Ben's M2 ruling).

      Seams: crates/wb-commands (the verb), crates/bench-gpu (a compare module: coordinate with the `lir` leaf's layout, which must have landed), scripts/gpu-parity/ (new, with its README and Traps; reuse shader-diff's sleepy handling by reading it, not by importing kit/). Not web/gpu.js (the `abi` leaf's).

      Tier: Sonnet build.
    blockedBy: [word, lir, abi]
    criteria:
      - "`node scripts/gpu-parity/cli.js check` passes swirl at 150 and 74 px over its param sets with GLSL within 1e-3 against the IR interpreter, its output in the report with the renderer line"
      - "The planted-fault run catches each fault or records why it escapes, shown by its output"
      - "Tests of the compare module (worst pixel, located line, override with and without a reason) pass in cargo test"

  - title: "A shading package in Bench: fract, mix, smoothstep, clamp, pmod, vnoise, fbm, ihash"
    ref: shade
    desc: |
      Why: Bench's core math has no `fract`, `mix`, `smoothstep`, plain `clamp` or floored `pmod` (kit/bench/LANGUAGE.md `[num.math-fns]`), and the fields sketches use them all, as will the dogfood legs and Lens Bench's per-pixel view. kit/dialects/fields carried them as intrinsics and a Library; a kit package in Bench serves every workbench (serve more than the founding examples) and adds no language surface.

      What: kit/bench/packages/<name>/ (working name `shade`; the `spec` leaf may rename it) with a wb-package.json and one .bench file exporting those functions over `f32` and the `vecNf` types, each with a doc comment. `ihash` is u32 Bench code (`*%`, `^`, `>>`), the hash of the Uncommon Math book's domain-warp, held to kit/dialects/fields' reference implementation on recorded inputs. Each function is tested on bench-eval and the IR interpreter, and through bench-gpu's lowering and its test-only interpreter, bit for bit.

      Already decided (project/2026-12-07-bench-gpu-plan.md, decision 7): a package, not core functions; GLSL built-ins may later replace a body as an optimization only.

      Seams: kit/bench/packages/<name>/, tests in crates/bench-gpu/tests (a new file; add it to tests/it/main.rs) and crates/bench-eval or bench-ir tests as fits. Not view.bench.

      Tier: Sonnet build.
    blockedBy: [word, lir]
    criteria:
      - "Every exported function has tests on bench-eval and the IR interpreter, and lowers through bench-gpu with the test-only interpreter agreeing bit for bit"
      - "ihash matches kit/dialects/fields' reference implementation on at least 1,000 recorded inputs"

  - title: "Dogfood: blind legs write gpu lambdas and surfaces from the kit's docs"
    ref: dogfood
    desc: |
      Why: AGENTS.md "Dogfood our own designs before locking them in". `[decide.gpu]`, the `surface` node and the shading package are drafts until fresh agents have used them; their difficulty is feedback on the design. Each design stage's dogfood includes a non-game leg (the overfit ruling).

      What: one ganged batch of blind legs, Sonnet with at least one Haiku and never Opus (dogfood tiers). Each gets START.md, API.md, LANGUAGE.md, MODULES.md, VIEWS.md, the task, the rules and a check.sh running `wb check` and `wb gpu` on its file. Three tasks, described in words with placeholders, never code: a fields-style texture sketch from a description; Lens Bench's per-pixel view (a test chart seen through the lens, non-founding, non-game); a non-game plot of a function of two variables as color bands with sliders. Each leg reports per component: the `gpu` word, the refusals and fix-its, wrapping operators, float to int, params as uniforms, the surface node and its pixel input, the shading package. A dated findings doc reads them as design research (project/dogfooding.md: behaviors wanted, five or more options each, converge), records the size of any massage, and lists the changes to `spec` and to the leaves after this one.

      Already decided: the process (project/dogfooding.md); blind legs get the kit's docs; read a leg's guess as friction, not as a spec.

      Seams: scripts/gpu-dogfood/ (task texts, check.sh, kept legs), a findings doc in project/. Changes the dogfood calls for are made by the main thread or new leaves, not by the legs.

      Open: whether float to int by floor, then clamp, then convert reads as natural. If not, the plan's question 3 goes to Ben.

      Tier: Opus design (the reading and converging); the legs Sonnet and Haiku.
    blockedBy: [spec, surface, parity, shade]
    criteria:
      - "A findings doc records each leg's per-component report, the options weighed per behavior, the recommendation and the size of the massage"
      - "Each change the findings call for is made in the spec text or filed as a leaf, listed in the doc"

  - title: "bench-gpu: records, tuples, enums, unions, optionals and bounded lists, as values and as uniforms"
    ref: aggregates
    desc: |
      Why: slice 1 refuses every aggregate with R002. Lens Bench's per-pixel view (non-founding) captures a `[Surface max 16]` and loops over it, and the dogfood legs will reach for records. kit/lir refused structs, optionals and lists outright; Bench's `[decide.gpu]` admits lists with `max`.

      What: lowering and emission of records and tuples (GLSL structs), enums (an int), non-recursive unions and optionals (a tagged struct; a closure union that is not recursive is GPU-able, per the Bench IR design), `[T max n]` (a fixed array and a count), `for` over such a list, and `match`. Captures of these types become uniform structs and arrays: the uniform table flattens them to leaf names with offsets, and wb-ui's word encoder fills them. A capture past GLSL ES 3.00's 224 vec4 fragment uniform slots is refused with its own R code. The test-only interpreter and the goldens grow to match.

      Already decided (project/2026-12-07-bench-gpu-plan.md, decisions 3 and 4, as the dogfood leaves them): the subset; captures are uniforms; recursive types never reach the GPU.

      Seams: crates/bench-gpu's lowering of types and values and its emitter; crates/wb-ui's uniform word encoder. **Shared-file risk with `proof`:** keep type and value lowering in its own module, apart from the proof pass, so the two leaves stay disjoint.

      Tier: Sonnet build.
    blockedBy: [dogfood]
    criteria:
      - "Tests: each aggregate form lowers, verifies, emits (goldens) and agrees bit for bit with the IR interpreter through the test-only interpreter"
      - "A capture of `[<record> max 16]` reaches the GPU as a uniform array, shown by a parity case in scripts/gpu-parity within tolerance"
      - "The uniform-limit refusal has a test with its code"

  - title: "bench-gpu: the trap proof pass and guarded spellings"
    ref: proof
    desc: |
      Why: Ben's call 3 means nothing that traps on the CPU may wrap or clamp silently on the GPU, so the `word` leaf refuses every trapping operation. Many are safe by construction, and refusing them makes ordinary shader code hostile. The Bench IR design gives this proof pass to bench-gpu ("The GPU and traps").

      What: a pass that marks a trapping operation proven, so the slot check and lowering admit it. First: `<xs>[<i>]` inside `for <i> in 0 ..< <xs>.count`, or `<xs>` of `max n` with `<i>` counting below n; integer `/` and `%` by a non-zero constant (and not -1 for a signed type); `int(<x>)` and `u32(<x>)` where `<x>` is whole by construction (floor, ceil, trunc, a round…) and in a known range (a ranged type, as `.clamped()` gives); ranged int arithmetic whose interval fits. Each refusal that remains names the fix (`+%`, a loop-bounded index, floor then clamp). The guarded spellings decision 7 lists that the `lir` leaf did not cover.

      Already decided (project/2026-12-07-bench-gpu-plan.md, decisions 3 and 7): the proofs above; no new syntax for float to int unless Ben rules otherwise (the plan's question 3).

      Seams: a proof module in crates/bench-gpu, and how the needs check consults it (crates/bench-ir/src/needs.rs records `trap` for every trapping operation; the IR design proposes nodes carrying `checked` or `proven`). Keep apart from `aggregates`' modules.

      Tier: Sonnet build.
    blockedBy: [dogfood]
    criteria:
      - "Tests: each proof admits its operation and the near miss (an index from another list, a divisor that may be zero, an unclamped floor) is still refused with its code and fix-it"
      - "domain-warp's ihash cell computation passes the check written with floor, clamped and int, shown by a test"

  - title: "Every fields sketch as Bench, within tolerance on the GPU"
    ref: fields
    desc: |
      Why: 4Czla0's first criterion: the fields examples, rewritten as Bench, render within tolerance of the interpreter. Fields is the founding shader example (kit/dialects/fields).

      What: examples/fields-live/fields.bench holds swirl, bulge, domain-warp (all three palettes) and the coverage sketch without its image half (images are parked: the plan's question 2), using the shading package. Rewrite the sketches' code to fit Bench's rules: example workbenches are sketches, not oracles. The parity script runs them all at the recorded grids and param sets, plus domain-warp's stress case with its override and recorded reason (kit/harness's stressCase: 1e-2, worst 5.18e-3 in the M2 findings).

      Already decided: tolerance 1e-3, overrides only with reasons; the IR interpreter is the reference; the CChrd0 leaf rebuilds the gallery entry and compares observable outputs with the JS version, not this one.

      Seams: examples/fields-live/, scripts/gpu-parity (cases only).

      Tier: Sonnet build.
    blockedBy: [aggregates, proof, shade, parity]
    criteria:
      - "`node scripts/gpu-parity/cli.js check` passes every fields sketch at the recorded grids and param sets within 1e-3 (the stress case within its stated override), output in the report"
      - "The prerelease parity test covers every sketch"

  - title: "Lens Bench's per-pixel view: a test chart seen through the lens, on the GPU"
    ref: lens
    desc: |
      Why: the contract beyond the founding examples (the overfit ruling): fields needs only scalars and an image, while a lens view needs records, a bounded list as a uniform, and a loop over it. Ben ordered "Lens Bench (with the virtual camera)" first among the gallery's Bench rewrites (CChrd0), and the spectral path tracer (rung 8) builds on the same pieces later.

      What: a view in examples/lens-bench-live/lens.bench that draws, per pixel, a test chart (a grid or a Siemens star, in the shading package's terms) as the lens images it. Each pixel's ray is traced through the surfaces, a `[Surface max 16]` captured as a uniform array, in f32. The lens's Grips and sliders change uniforms without a recompile. A parity case holds it within tolerance.

      Already decided: the subset and uniforms as the dogfood left them; the pixel input in the surface's frame (millimeters on the sensor) if `spec` chose option c.

      Seams: examples/lens-bench-live/lens.bench (a new view and its helpers; the leaf p8UBsO's views stay as they are), scripts/gpu-parity (a case).

      Open: f32 ray tracing through a strong lens may lose more than 1e-3 in color near the edge of the field. If so, record the measurement and either choose a chart and field that hold, or carry an override with its reason. Never loosen the kit's figure.

      Tier: Sonnet build.
    blockedBy: [aggregates, proof, shade, parity]
    criteria:
      - "A sleepy screenshot shows the chart through the doublet in the page, and another after a Grip drag changes it"
      - "The parity case passes within tolerance (or its override and reason are recorded), output in the report"

  - title: "The pixel debugger's CPU form: one pixel's trace beside the GPU's value"
    ref: debugger
    desc: |
      Why: 4Czla0's What: "the pixel debugger steps a pixel's CPU form". A shader reports only its output (kit/harness "What a report can and cannot say"), so the IR interpreter's trace of one pixel is where a person sees which operation made a color.

      What: a bench-gpu call that runs the lifted function on the IR interpreter with a tracer (`Interp::with_tracer`), with the surface's captured values and one pixel's input, and returns the steps with their Bench spans; plus the GPU's value for that pixel through a one-pixel GpuRead. `wb gpu --pixel <i>,<j>` prints both. The page's debugger UI is the wb-core page leaf's (ZmcE7w, planned by plan60a): give it the call and the readback, and write the seam into both READMEs.

      Already decided (project/2026-12-07-bench-gpu-plan.md, decision 11): the CPU form is the IR interpreter's trace, the reference, not the test-only GPU-LIR interpreter.

      Seams: crates/bench-gpu (the call), crates/wb-commands (the flag), READMEs. Not wb-core's UI.

      Tier: Sonnet build.
    blockedBy: [surface, parity]
    criteria:
      - "A test traces one swirl pixel and its last step's value equals the reference pixel; `wb gpu --pixel` prints the trace and, with sleepy, the GPU's value within tolerance"

  - title: "Close bench-gpu: decide.gpu final, every refusal tested, size and findings recorded"
    ref: close
    desc: |
      Why: 4Czla0's definition of done. Its criteria live here so they get checked.

      What: drop "provisional" and "draft" from `[decide.gpu]` and VIEWS.md's surface entry, in the form the dogfood left them; add a passing and a refusing test for `decide.gpu` and remove it from PENDING in crates/bench-check/tests/it/coverage_modules.rs; audit that each R code and each verifier code has a test with its code; record the wasm size (and whether Ben's question 1 was answered); file the parked items in project/backlog.md (images and samplers, multi-pass and accumulation, WGSL and compute, a uniform buffer past the uniform limit, u8/u16/i16), each with what would un-park it; write a dated findings doc (what was built, the parity figures with their commands, what the dogfood changed); update the core plan's and the crates' READMEs. The main thread runs the prerelease suite at wrap-up.

      Seams: docs, coverage_modules.rs, the backlog.

      Tier: Sonnet build.
    blockedBy: [fields, lens, debugger]
    criteria:
      - "The fields examples, rewritten as Bench, render within tolerance of the interpreter, shown by the parity script"
      - "Each refusal has a test with its code"
      - "MODULES.md's decide.gpu has a passing and a refusing test, and coverage_modules.rs no longer lists it as PENDING"
      - "A dated findings doc and the backlog entries exist, each figure with its command"
```
