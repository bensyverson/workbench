// Draws a leg's accumulating scenes on a real GPU (sandbox off) as PNGs, for a person to look at. It asks for no CPU
// reference at the picture's size, so a path tracer takes seconds, not the hour the interpreter would.
//   node scenes-gpu.js <leg> <file.bench> <out prefix> <side> <passes> <program>...
import { spawnSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { draw, findSleepy } from "../../gpu-parity/lib.js";
import { pngOf, unusable } from "./accum.js";
const [leg, file, out, side, passes, ...names] = process.argv.slice(2);
/** `wb gpu --json` for one Program at a tiny grid. @param {string} n @param {number} grid */
const ask = (n, grid) => {
  const r = spawnSync(`${leg}/bin/wb`, ["gpu", `${leg}/${file}`, "--program", n, "--grid", String(grid), "--passes", "1", "--json"], { encoding: "utf8", maxBuffer: 1 << 30, timeout: 40000 });
  if (r.status !== 0) throw new Error(`${n}: ${r.signal ?? ""} ${(r.stderr || r.stdout).slice(0, 300)}`);
  return JSON.parse(r.stdout);
};
// The words at the wanted side, from those at 1 and 2: only the page's size may differ, as the floats 1 and 2.
/** The bits of an f32. @param {number} v */
const bits = (v) => new Uint32Array(new Float32Array([v]).buffer)[0];
/** @param {number[]} one @param {number[]} two */
const sized = (one, two) => {
  if (one.length !== two.length) throw new Error("the words change length with the grid");
  let changed = 0;
  const out = one.map((w, i) => {
    if (w >>> 0 === two[i] >>> 0) return w;
    if (w >>> 0 !== bits(1) || two[i] >>> 0 !== bits(2)) throw new Error(`word ${i} is not the size`);
    changed++;
    return bits(Number(side));
  });
  if (changed !== 2) throw new Error(`${changed} words changed, not 2`);
  return out;
};
const jobs = names.map((n) => {
  const [one, two] = [ask(n, 1), ask(n, 2)];
  if (one.glsl !== two.glsl) throw new Error("the shader changes with the grid");
  return { glsl: one.glsl, table: one.table, width: Number(side), height: Number(side), words: [sized(one.sets[0].words, two.sets[0].words)], accumulate: { passes: Number(passes), show: one.accumulate.show, showWords: [one.sets[0].showWords] } };
});
const sleepy = findSleepy();
if (!sleepy) throw new Error("`sleepy` is not installed (brew install bensyverson/tap/sleepy)");
const got = draw(sleepy, jobs);
got.jobs.forEach((g, i) => {
  if (g.error) {
    process.exitCode = 1;
    return console.log(names[i], g.error);
  }
  const b = Buffer.from(g.sets[0], "base64");
  const f = new Float32Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.length));
  writeFileSync(`${out}-${names[i]}.png`, pngOf(f, Number(side), Number(side)));
  // a blank picture is no render: a heavy scene at many passes comes back empty with no error from the GPU
  const why = unusable(f, "accumulate");
  if (why) process.exitCode = 1;
  console.log(names[i], why ? `NOT DRAWN: ${why}; try a smaller side or fewer passes` : "ok");
});
