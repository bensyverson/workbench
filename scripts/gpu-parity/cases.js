// The recorded cases of the GPU parity check, and the planted faults.
//
// Swirl is the fields example's surface (examples/fields-live/fields.bench) at 150 and 74 pixels. The grids avoid ties:
// swirl's picture has hard edges (the grid's lines, the lens's rim), and a pixel center that lands exactly on one would
// flip between two colors on any rounding difference, so the check would measure the tie and not the shader. 150 is the
// book's panel, where a pixel center is `i + 0.5` and the lines sit at multiples of 10; 74 is not a divisor of it, so its
// centers (`(i + 0.5) * 150 / 74`) fall between the lines. The param sets are bench-gpu's swirl sets
// (crates/bench-gpu/tests/it/swirl.rs): a lens at the middle, one off to a side turned the other way, and a flat one at a corner.

/** @import { Case } from "./lib.js" */

const SWIRL = "examples/fields-live/fields.bench";
const SWIRL_SETS = ["angle=2.4,cx=75,cy=75", "angle=-5.5,cx=40,cy=110", "angle=0,cx=150,cy=0"];
// Continuous value noise and fbm (the shade package), whose lattice step is floor, clamp, convert and a mask: the proof
// leaf's path to the GPU. Unlike swirl it has no hard edges, so its worst difference is the driver's rounding itself.
const NOISE = "bench/examples/noise-gpu.bench";
const NOISE_SETS = ["scale=6", "scale=23.7", "scale=1"];
// A captured `[Optic max 16]` (a list of records, a uniform struct with an array) looped over for every pixel: the shape
// of Lens Bench's per-pixel view. Continuous, so it measures the figure.
const LENS = "bench/examples/lens-gpu.bench";
const LENS_SETS = ["power=0.02", "power=0.045", "power=0.005"];

// A fixed 8 by 8 `host.Picture` under a 3 by 3 blur of `shade.texel`: the first case with a texture, so the page's upload,
// unit binding and `texelFetch` are held to the interpreter's `texel`. Each pixel center falls inside one texel, so there is no tie.
const BLUR = "bench/examples/blur-gpu.bench";
const BLUR_SETS = ["gain=1", "gain=1.7", "gain=0.6"];

// 300 marbles (a record of three `f32`, an `int` that is -1 on every third, a flag) and a 1000-sample `[f32 max 1000]`: each far past
// the uniform limit, so each is an RGBA32UI data texture the page uploads and the shader reads a word at a time with `texelFetch`.
// The page's upload, the unit binding, the word layout and the bit casts are held to the interpreter's items.
const DATA = "bench/examples/data-gpu.bench";
const DATA_SETS = ["gain=1", "gain=1.7", "gain=0.6"];
// The same with lists that cross a 2048-texel row (3000 marbles are 3750 texels, 9000 samples 2250): the texture is 2048 wide and two rows
// high, so the shader's `(k & 2047, k >> 11)` wrap and the page's upload of a tall texture are held to the interpreter.
const DATA_WRAP = "bench/examples/data-wrap-gpu.bench";

// An accumulating surface (`accumulate`, VIEWS.md `[gpu.accumulate]`): a jittered supersample of a disc and a checker, the jitter a
// function of the pass index in integer arithmetic (so the interpreter and the GPU use the same offsets exactly), 16 passes. The
// reference is the interpreter's f32 mean over the passes; the GPU adds in f32, in pass order, so a deterministic shader keeps the
// kit's figure. The page's progressive job (ping-pong, restart) is held by web/test/gpu-accumulate.test.mjs; the draw here is a read.
const ACCUM = "bench/examples/accum-gpu.bench";
const ACCUM_SETS = ["gain=1", "gain=1.7", "gain=0.6"];

// The other fields sketches, one file each (a package has one `language`), at the harness's recorded grids and param sets
// (the retired JS harness/cases.js, the JS kit's shader-diff): bulge at the book's 150-pixel panel; domain-warp at 132 by 90 over every
// palette crossed with every level, each with its own t, seed and k; coverage at 64 by 48. Bulge's picture is piecewise
// constant like swirl's, so it runs only at 150, where the centers sit between the grid's edges; the warp and the coverage
// sketch are continuous and measure the figure itself.
const BULGE = "examples/fields-live/bulge.bench";
const BULGE_SETS = ["strength=0.85,cx=75,cy=75", "strength=0.2,cx=60.3,cy=80.7", "strength=1,cx=0,cy=150"];
const WARP = "examples/fields-live/domain-warp.bench";
const WARP_SETS = ["fog", "grey", "marble"].flatMap((_, pal) =>
  [0, 1, 2].map((levels) => `palette=${pal},levels=${levels},t=${levels * 1.3},seed=${1 + levels * 7},k=${4 - levels}`),
);
const WARP_STRESS_SETS = [0, 1, 2].flatMap((pal) => [0, 600].map((t) => `palette=${pal},levels=2,t=${t},scale=8,k=8,seed=99`));
const COVERAGE = "examples/fields-live/coverage.bench";
const COVERAGE_SETS = ["k=3,shift=0.25,t=0", "k=5.5,shift=-0.7,t=2", "k=1.2,shift=0.9,t=0.5"];

// The one override of the figure: domain-warp at the edge of its ranges (the retired JS harness's stressCase, the M2 findings'
// open ruling 1), whose reason the verb prints with the figure.
const STRESS_FIGURE = {
  tolerance: 1e-2,
  reason:
    "worst 5.18e-3 recorded on Apple's GPU through WebKit for the JS kit's domain-warp (5.2x the target's 1e-3; 4.85e-3 on the 2026-11-24 rerun): five octaves of noise chained twice at the largest k and seed amplify an f32 rounding difference; the cause is not established (fused multiply-add on this GPU is one candidate), see project/2026-11-23-m2-findings.md",
};

// Lens Bench's "chartImage" view: a test chart traced per pixel through the doublet (12 rays a pixel through three
// spherical surfaces, in f32), over the chart's distance. The picture is continuous (grid lines and the vignetting
// weight have soft edges), so it measures the figure, not a tie.
const CHART = "examples/lens-bench-live/lens.bench";
const CHART_SETS = ["object=500", "object=250", "object=1500"];

/** @type {Case[]} */
export const CASES = [
  { name: "noise-64", file: NOISE, grid: "64", sets: NOISE_SETS },
  { name: "lens-64", file: LENS, grid: "64", sets: LENS_SETS },
  { name: "chart-64", file: CHART, grid: "64", view: "chartImage", sets: CHART_SETS },
  { name: "blur-64", file: BLUR, grid: "64", sets: BLUR_SETS },
  { name: "data-64", file: DATA, grid: "64", sets: DATA_SETS },
  { name: "data-wrap-64", file: DATA_WRAP, grid: "64", sets: DATA_SETS },
  { name: "accum-64", file: ACCUM, grid: "64", sets: ACCUM_SETS, passes: 16 },
  { name: "swirl-150", file: SWIRL, grid: "150", sets: SWIRL_SETS },
  { name: "bulge-150", file: BULGE, grid: "150", sets: BULGE_SETS },
  { name: "domain-warp-132x90", file: WARP, grid: "132x90", sets: WARP_SETS },
  { name: "domain-warp-stress", file: WARP, grid: "132x90", sets: WARP_STRESS_SETS, figure: STRESS_FIGURE },
  { name: "coverage-64x48", file: COVERAGE, grid: "64x48", sets: COVERAGE_SETS },
  // last: the planted faults run over the last case (swirl at 74)
  { name: "swirl-74", file: SWIRL, grid: "74", sets: SWIRL_SETS },
];

/**
 * @typedef {object} Fault
 * @property {string} id
 * @property {"operator" | "constant" | "swizzle" | "rounding" | "spelling" | "alpha" | "frame"} kind
 * @property {string} what
 * @property {(glsl: string) => string} plant  the emitted text with the fault in it; throws when its site is not there
 * @property {string} [escapes]  why the fault is expected to go unnoticed
 */

/**
 * A replacement of one exact piece of the emitted text.
 * @param {string} from
 * @param {string} to
 * @returns {(glsl: string) => string}
 */
function swap(from, to) {
  return (glsl) => {
    const n = glsl.split(from).length - 1;
    if (n !== 1) throw new Error(`the fault's site \`${from}\` is in the emitted text ${n} times, not once`);
    return glsl.replace(from, () => to);
  };
}

/** @type {Fault[]} */
export const FAULTS = [
  { id: "turn-adds", kind: "operator", what: "the lens's turn `(pc * pc) * angle` is a sum", plant: swap("(pc * pc) * angle", "(pc * pc) + angle") },
  { id: "rotate-sign", kind: "operator", what: "the rotation's `(d.x * co) - (d.y * s)` is a sum", plant: swap("(d.x * co) - (d.y * s)", "(d.x * co) + (d.y * s)") },
  { id: "rim-compare", kind: "operator", what: "the lens's rim test `dist < 63.0` is `dist > 63.0`", plant: swap("dist < 63.0", "dist > 63.0") },
  { id: "red-nudged", kind: "constant", what: "the grid's red `0.886` becomes `0.890` (4e-3 higher)", plant: swap("vec4(0.886,", "vec4(0.890,") },
  { id: "radius-nudged", kind: "constant", what: "the lens's radius `63.0` becomes `64.0` where the falloff uses it", plant: swap("(63.0 - dist) / 63.0", "(64.0 - dist) / 64.0") },
  {
    id: "red-nudged-small",
    kind: "constant",
    what: "the grid's red `0.886` becomes `0.8865` (5e-4 higher, under the figure)",
    plant: swap("vec4(0.886,", "vec4(0.8865,"),
    escapes: "5e-4 is under the kit's figure (1e-3), so no readback can tell it from the driver's rounding; it is the width of the figure, not a hole in the check (the same fault escapes the retired JS harness's GLSL pair, and only its exact JS pair catches it)",
  },
  { id: "grid-reads-y", kind: "swizzle", what: "the grid's first coordinate reads `q.y`", plant: swap("float gx = pmod(q.x, 10.0);", "float gx = pmod(q.y, 10.0);") },
  { id: "uv-swapped", kind: "swizzle", what: "main passes the pixel as `wb_uv.yx`", plant: swap("(wb_uv)", "(wb_uv.yx)") },
  {
    id: "color-reordered",
    kind: "swizzle",
    what: "main writes the color as `.bgra`",
    plant: (glsl) => {
      const out = glsl.replace(/wb_color = (lambda_\w+\(wb_uv\));/, "wb_color = $1.bgra;");
      if (out === glsl) throw new Error("the fault's site, main's `wb_color = lambda_...(wb_uv);`, is not in the emitted text");
      return out;
    },
  },
  { id: "pmod-no-floor", kind: "rounding", what: "pmod loses its `floor`", plant: swap("x - (m * floor(x / m))", "x - (m * (x / m))") },
  { id: "grid-cell-no-floor", kind: "rounding", what: "the grid's cell index loses its `floor`", plant: swap("pmod(floor(q.x / 10.0), 5.0) == 0.0", "pmod(q.x / 10.0, 5.0) == 0.0") },
  { id: "sin-as-cos", kind: "spelling", what: "the rotation's `sin(th)` is spelled `cos`", plant: swap("float s = sin(th);", "float s = cos(th);") },
  { id: "alpha-half", kind: "alpha", what: "the grid's white is written with alpha 0.5", plant: swap("return vec4(1.0, 1.0, 1.0, 1.0);", "return vec4(1.0, 1.0, 1.0, 0.5);") },
  {
    id: "alpha-near-one",
    kind: "alpha",
    what: "the grid's white is written with alpha 0.9999 (inside the figure's width, outside exact)",
    plant: swap("return vec4(1.0, 1.0, 1.0, 1.0);", "return vec4(1.0, 1.0, 1.0, 0.9999);"),
  },
  {
    id: "frame-origin-dropped",
    kind: "frame",
    what: "main drops `wb_frame.xy +`",
    plant: swap("wb_frame.xy + gl_FragCoord.xy", "gl_FragCoord.xy"),
    escapes: "swirl's frame starts at the origin (0, 0), so the offset it adds is zero: the fixture cannot see this fault. A surface whose frame is not at the origin would; none of the recorded cases is.",
  },
  {
    id: "mediump",
    kind: "spelling",
    what: "`precision highp float` becomes `mediump`",
    plant: swap("precision highp float;", "precision mediump float;"),
    escapes: "recorded on the renderer of the first run (Apple GPU through WebKit), where mediump behaves as 32-bit floats; a property of that GPU, not of GLSL (the retired JS harness found the same, 2026-11-23)",
  },
];
