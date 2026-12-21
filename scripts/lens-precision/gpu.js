// The f32 trace on this machine's GPU: a surface that traces one ray a pixel, drawn with scripts/gpu-parity's page in
// sleepy, and compared in micrometers with the interpreter's f32 reference and with f64. Needs the sandbox off.
// `node scripts/lens-precision/gpu.js [--grid 128]`
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { draw, findSleepy, jobOf, readbackBytes, rendererLine, shaderOf } from "../gpu-parity/lib.js";
import { trace } from "./emulate.js";
import { BENCH, ROOT } from "./run.js";
import { FIELDS, imageZ, RADIUS, surfacesAt, WAVELENGTHS, Z_START } from "./sonnar.js";
import { percentile } from "./stats.js";

/** A float literal of Bench. @param {number} v */
const lit = (v) => (Number.isInteger(v) ? `${v}.0` : String(v));

/** The pixels of a square frame span the ray disk. The frame is 128 units and the grid a power of two, so that a pixel's center comes out exact in f32: in other sizes it is rounded, and the ray with it. @param {number} nm */
function surfaceFile(nm) {
  const lens = surfacesAt(nm).map((s) => `    S32(r: ${lit(s.r)}, z: ${lit(Math.fround(s.z))}, semi: ${lit(s.semi)}, n: ${lit(Math.fround(s.n))}),`);
  return `${readFileSync(BENCH, "utf8").replace("bench 1\n", "bench 1\nuse view { Node, View, Extent, el, surface }\n")}
pub builder Rays { field: Param<f64> }
record State { shown: bool }
pub language Rays {
  fn clock(p: Rays) -> Clock { return .demand }
  fn init(p: Rays) -> State { return State(shown: true) }
  fn text(st: State, p: Rays) -> String { return "{p.name}" }
}
pub let rays = Rays().field(param(0.0, in: 0.0...30.0))

fn pixel(lens: [S32 max 16], pt: vec2f, k: f32, cy: f32, d: vec3f, zImage: f32) -> vec4f {
  let o = vec3f((pt.x - 64.0) * k, (pt.y - 64.0) * k + cy, ${lit(Z_START)})
  let h = trace32(lens, o, d, zImage, 0, false)
  return vec4f(h.x, h.y, h.z, 1.0)
}

frame square: 2

pub ui Rays {
  frame square(st: State, p: Rays) -> Extent {
    return Extent(min: vec2(0.0, 0.0), max: vec2(128.0, 128.0), y: .up)
  }
  /// Rays
  fn show(st: State, p: Rays, v: View) -> Node @ square {
    let th = p.field.value * pi / 180.0
    let d = vec3f(vec3(0.0, sin(th), cos(th)))
    let cy = f32(${lit(Z_START)} * sin(th) / cos(th))
    let k = f32(${lit(RADIUS / 64)})
    let zImage = f32(${lit(imageZ())})
    let lens: [S32 max 16] = [
${lens.join("\n")}
    ]
    return el(.svg, .(), [surface((pt) => pixel(lens, pt, k, cy, d, zImage), .(x: 0.0, y: 0.0, width: 128.0, height: 128.0))])
  }
}
`;
}

const { values } = parseArgs({ options: { grid: { type: "string" } } });
const grid = Number(values.grid ?? 128);
const wb = process.env.WB ?? `${ROOT}target/debug/wb`;
const sleepy = findSleepy();
if (!sleepy) throw new Error("no sleepy: brew install bensyverson/tap/sleepy");
const dir = mkdtempSync(join(tmpdir(), "lens-precision-"));
const shaders = WAVELENGTHS.map((nm) => {
  const file = join(dir, `rays-${Math.round(nm)}.bench`);
  writeFileSync(file, surfaceFile(nm));
  return shaderOf(wb, { name: `rays-${nm}`, file, grid: String(grid), sets: FIELDS.map((f) => `field=${f}`) });
});
const drawn = draw(sleepy, shaders.map((s) => jobOf(s)));
if (drawn.renderer) console.log(rendererLine(drawn.renderer));
console.log(`grid ${grid}x${grid}, one ray a pixel; transverse differences in um over rays that all compared sides bring to the image`);
console.log("| nm | field | rays | GPU-ref worst | GPU-f64 median | GPU-f64 p99 | GPU-f64 worst | ref-f64 worst | codes differ GPU/ref | codes differ GPU/f64 | emulation = reference |");
console.log("|---|---|---|---|---|---|---|---|---|---|---|");
const g = (/** @type {number} */ v) => v.toPrecision(3);
for (const [w, nm] of WAVELENGTHS.entries()) {
  const job = drawn.jobs[w];
  if (job.error) throw new Error(`the GPU did not draw: ${job.error}`);
  const lens = surfacesAt(nm);
  for (const [s, fieldDeg] of FIELDS.entries()) {
    const bytes = readbackBytes([job.sets[s]]);
    const reference = shaders[w].sets[s].reference;
    const th = (fieldDeg * Math.PI) / 180;
    const d = [0, Math.fround(Math.sin(th)), Math.fround(Math.cos(th))];
    const cy = Math.fround((Z_START * Math.sin(th)) / Math.cos(th));
    const k = Math.fround(RADIUS / 64);
    /** @type {number[]} */ const gpuRef = [];
    /** @type {number[]} */ const gpu64 = [];
    /** @type {number[]} */ const ref64 = [];
    let codesRef = 0;
    let codes64 = 0;
    let emulated = 0;
    for (let j = 0; j < grid; j++) {
      for (let i = 0; i < grid; i++) {
        const at = (j * grid + i) * 4;
        const gpu = [0, 1, 2].map((c) => bytes.readFloatLE((at + c) * 4));
        const ref = reference.slice(at, at + 3).map(Math.fround);
        const px = ((i + 0.5) * 128) / grid;
        const py = ((j + 0.5) * 128) / grid;
        const origin = [Math.fround(Math.fround(px - 64) * k), Math.fround(Math.fround(Math.fround(py - 64) * k) + cy), Z_START];
        const single = trace(lens, origin, d, imageZ(), () => true);
        if (single.code === ref[2] && (ref[2] !== 0 || (single.x === ref[0] && single.y === ref[1]))) emulated++;
        const exact = trace(lens, origin, d, imageZ(), () => false);
        if (gpu[2] !== ref[2]) codesRef++;
        if ((gpu[2] === 0) !== (exact.code === 0)) codes64++;
        if (gpu[2] !== 0 || ref[2] !== 0 || exact.code !== 0) continue;
        gpuRef.push(Math.hypot(gpu[0] - ref[0], gpu[1] - ref[1]) * 1000);
        gpu64.push(Math.hypot(gpu[0] - exact.x, gpu[1] - exact.y) * 1000);
        ref64.push(Math.hypot(ref[0] - exact.x, ref[1] - exact.y) * 1000);
      }
    }
    console.log(`| ${nm} | ${fieldDeg} | ${gpu64.length} | ${g(percentile(gpuRef, 100))} | ${g(percentile(gpu64, 50))} | ${g(percentile(gpu64, 99))} | ${g(percentile(gpu64, 100))} | ${g(percentile(ref64, 100))} | ${codesRef} | ${codes64} | ${emulated}/${grid * grid} |`);
  }
}
