# A data-texture capture: a sketch (2026-12-16, leaf vA4Z1F)

Why: R008 caps a captured scene at 224 fragment `vec4` rows. Measured today (bisect over
`wb gpu probe.bench --grid 2x2`, a view whose surface lambda captures one list): **every list shape —
`[f32 max n]`, `[vec2f max n]`, `[vec4f max n]`, `[Tri max n]` of a record of three `f32` — stops at
n = 221**, because the kit lays a list out as `{count, items[n]}` and counts every array element on
its own row (`Module::std140`, crates/bench-gpu/src/lir.rs: element stride = element size rounded up
to 16, array aligned to 16), so a capture of `n` items is `n + 1` rows whatever the item type, and
`lower` keeps back the page's 2 rows. Per element the kit wastes 12 B of every 16 for `f32`, 8 B for
`vec2f`, 4 B for `vec3f`/`Tri`, 0 for `vec4f`. (Desktop GL's std140 packs scalar arrays at a 4-byte
stride — my recollection, not verified here; the kit's comment claims GLSL ES 3.00 appendix A.7
packs no looser. If ES 3.0 does pack, f32 lists have ~4x the rows R008 refuses, and that is a
cheaper lever than textures; it wants a ruling against the spec text before anyone acts on it.)
A CSG scene (the ambition ladder's rung: a postfix program, primitives, materials, lens elements —
thousands of floats) passes 221 quickly, so the capture has to leave the uniform array. This sketch
is what a data-texture capture would be end to end. **Nothing here is built; every line count is an
unmeasured estimate.**

## What is measured first

The page's WebGL2 context (`canvas.getContext("webgl2")`, no attributes, the call `web/gpu.js`
`contextOf` makes) on both engines the kit tests, headless, through the repo's own drivers
(`scripts/host-conformance/chromium.js` with its `GPU_FLAGS`, and `sleepy`), 2026-12-17,
`node /tmp/q-tex-r008/caps.mjs [chromium|sleepy]`:

| | headless Brave (Chromium 159 family, ANGLE/Metal) | sleepy (WebKit) |
|---|---|---|
| RGBA32F upload + `texelFetch` | exact: (0.25, 0.5, 0.75, 1.0) reads back (64, 128, 191, 255) | same |
| out-of-range `texelFetch` | (0, 0, 0, 0): WebGL's zero, as the spec requires | same |
| `texture()` sampling of RGBA32F, NEAREST | exact | same |
| `EXT_color_buffer_float` | present; an RGBA32F attachment is a complete framebuffer | present; complete |
| `EXT_float_blend`, `OES_texture_float_linear` | present | present |
| `MAX_FRAGMENT_UNIFORM_VECTORS` | 1024 (the 224 is a floor, not the device) | 1024 |
| `MAX_TEXTURE_SIZE` | 16384 | 16384 |

So the whole design rests on capabilities both test engines already have, and the zero-on-miss
fetch means an out-of-range index behaves like the list's zero-filled items past `count` — the
emitter does not have to invent a convention.

## The capture kind

A capture becomes one of two kinds: **struct** (today: `{count, items}` as one uniform struct) or
**data** (the list's items as a texture; `count` stays a one-word uniform so the loop bound costs
one row, not `n`). The two kinds are the same Bench value — the difference is a lowering decision,
so the interpreter, the reference and `compare` never see it.

The open question is the author's spelling, because the capture is lifted from a view's local and
the view package would have to carry the choice:

- **Surface attribute** (`surface((uv) => shaded(xs, uv), .(x: …, data: [xs]))`): the surface
  already takes attributes and `wb check` already lowers the slot; the attribute names the capture
  locals that go as data. Chosen: it keeps the decision where the shader is declared, it is checkable
  (`wb check` can refuse a name that is not a capture), and it needs no new Bench type.
- Alternatives passed over: a `data(...)` wrapper function in the lambda body (the lift would have
  to see through a call to find the captured value — more machinery in bench-ir for no gain); an
  automatic rule ("lists past N rows become data") — implicit magic, and it changes a program's
  wire format behind the author's back.

The attribute is a view-package surface attribute, so `bench/VIEWS.md` `[gpu.surface-attrs]` gains
one name and W007 keeps refusing the rest.

## Layout: list to texels

Items pack into one `TEXTURE_2D` of `RGBA32F`, row-major: item `i` occupies whole texels starting
at word `words_of(item) * i` (the list's own word layout — `Module::words_of` — is the packing rule,
so the host and the shader share one arithmetic and no second layout is invented). Width is a
constant the emitter writes (4096, far under the 16384 both engines report; a constant keeps the
`i / W`, `i % W` index arithmetic compile-time), height `ceil(total_words / (4 * width))`. The
format is RGBA32F for every element type in the first slice (measured working); R32F/RG32F for
`f32`/`vec2f` lists is a later saving, not a prerequisite — WebGL2's sized float formats are core,
no extension is needed to *sample* them.

## The emitter and the verifier (bench-gpu)

- `Uniform` gains its kind; a data capture emits `uniform sampler2D u_xs;` plus `uniform int
  u_xs_count;` instead of the struct. `Module::uniform_rows` counts neither (samplers do not take
  `vec4` rows; `MAX_FRAGMENT_UNIFORM_VECTORS` is the vec4 budget — the sampler count is bounded by
  `MAX_TEXTURE_IMAGE_UNITS`, 16 guaranteed... unmeasured here, and a scene is one capture, not many).
- `Index` over a data capture emits `texelFetch(u_xs, ivec2(i % WB, i / WB), 0)` — `WB` the width
  constant — where the struct kind emits `xs.items[i]`. Out of range, WebGL returns zero (measured
  above), which is exactly the value the struct kind's zero-filled items give: the two kinds agree
  pixel for pixel without a special case, and `compare` needs no figure change.
- The verifier gains the rules a new kind needs: a data capture's element must be packable (the
  aggregate rules already refuse strings, maps, `u8`, `u16`, `i16`, self-containing types — R002);
  `max` past 0; the computed height past 0. A new Y code guards "a data capture read as a struct"
  and the reverse.
- R008 stops counting data captures: the refusal's message already names the largest capture, and
  with the capture in a texture the scene's size is bounded by the texture, not the uniform array.

## The page's upload: host plumbing, no application decision

The wire today (`crates/wb-abi/src/gpu.rs`, version 9): a `GpuTable` of `{name, ty, size, len}`
rows and a draw carrying the words' bytes; `web/gpu.js` `render` sets each uniform by the generic
`uniform{size}{f|i|ui}v` rule and holds no opinion about what a uniform is for. A data capture adds
one table entry kind — `{name, format, width, height, bytes}` — and the draw carries the bytes
beside the words (or the table carries them; the draw's `f` is already a byte count, so bytes on
the draw is the smaller wire change). The page's whole job: `texImage2D` from the bytes,
`NEAREST`/`CLAMP_TO_EDGE`, bind to a unit, `uniform1i` for the sampler — the same generic rule the
table already exists to serve: **the kit decides the layout, the page moves the bytes**. `readGpuTable`
in `web/abi.js` and `wb gpu`'s printed table grow one row kind each. The parity driver
(`scripts/gpu-parity/lib.js`) passes the bytes through unchanged, as it passes the words.

## The parity check

`compare` compares pixels to the IR interpreter's reference and never sees captures' kinds, so it
changes nothing; the interpreter runs the original Bench list. What changes is the plumbing that
gets the same shader to a real GPU: the driver sends the table and the bytes, and a new parity case
(cases.js) captures a list past 221 — the probe's own `probe.bench` shape, `[f32 max 1000]` —
lowers, draws and reads back within the figure. That case is the probe promoted: it is the first
real capture R008 refuses today, which is also the backlog's un-park condition
([backlog](backlog.md), 2026-12-07 "a uniform buffer or texture for captures past the uniform limit":
"a real capture that R008 refuses (a large scene list, a lookup table)"). The backlog's other
texture item (a `gpu` function sampling an *image*, 2026-12-07) shares the sampler plumbing but not
this design: an image's pixels come from a `Bytes` the Program holds, a data capture's from the
list's own words.

## Metal

The LIR stays backend-neutral, as it is for the WGSL plan: a data capture is one node shape, and
each emitter spells it. MSL has no 224-row problem at all — the same bytes become a
`buffer<Tri>` argument and `items[i]` is an index into it; no texture, no width constant, and the
cap that shapes this whole sketch does not exist on that path. The fragment-function buffer limit
is far past any scene (unmeasured; Apple's guidance puts scenes in argument buffers with compute —
[the research doc](2026-12-16-gpu-csg-research.md) section 5).

## Cost (all estimates, unmeasured)

| Piece | Lines |
|---|---|
| bench-gpu: capture kind, lowering, emitter, verifier, rows | 200–300 |
| bench-ir: the attribute survives the lift and the slot check | 40–80 |
| view package + W007: the `data` surface attribute | 20–40 |
| wb-abi: table version 10, the bytes on the draw; `web/abi.js` | 80–120 |
| web/gpu.js: texImage2D, sampler, the generic-rule extension | 40–60 |
| wb-ui `surface` / wb-commands `wb gpu`: fill and print the bytes | 40–70 |
| gpu-parity: bytes through the driver; the past-221 case | 30–50 |
| tests (lowering, emitter golden, verifier, refusal, parity case) | 250–400 |
| **total** | **700–1100** |

## What this does not solve

The sketch removes the *capacity* cap only. A CSG shader still needs the interval stack, which the
lowering refuses today (stores into list items, R002 — [the research doc](2026-12-16-gpu-csg-research.md)
section 1's first break), and per-draw time is unmeasured. A data texture is capability item 2 of
that doc's list; item 1 (the stack) is still ahead of it for the CSG leg specifically.