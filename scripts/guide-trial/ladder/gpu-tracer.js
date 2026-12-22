// Rung 4c's GPU half, run by the main thread (sandbox off, a real GPU, nothing else running). It draws the leg's own
// shaders with the real web/gpu.js in a headless browser (`sleepy`) and leaves what it measured in `<leg>.run/`, which
// check-tracer-gpu.js reads.
//   node gpu-tracer.js readback <leg>   4.4, 4.6, 4.7: the accumulating surface at its own passes or 64, and scene 4,
//                                       each at 64x64; the first is compared with `wb gpu`'s reference, on fewer pixels and
//                                       passes when the interpreter is slow; writes gpu-readback.json, *.bin and *.png
//   node gpu-tracer.js speed <leg> --samples-per-step <n> [--program <name>] [--file <f>]
//                                       4.10: passes a second at 256x256 against the CPU route's samples a second, the CPU
//                                       route being the Program's clocked step (`wb bench play --engine c`)
//   node gpu-tracer.js speed <leg> --cpu-cmd '<shell command>' --cpu-samples <n>
//                                       the same, the CPU route being a command (run in the leg) that computes <n> samples
// `<leg>.run/tracer-gpu.json` declares what cannot be found: {"accumulate": {"file","program","surface","set"},
// "scene4": {...}, "marbles": <counted>}. $WB names another wb than the leg's own bin/wb.
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { draw, findSleepy, plain, rendererLine } from "../../gpu-parity/lib.js";
import { discover, figures, legFiles, named, pngOf, probeSurface, runJson, wbGpu } from "./accum.js";
import { scene4Of } from "./check-tracer-gpu.js";
import { isMain } from "./common.js";

/** The side of the readback, and of the speed measure. */
export const READ_SIDE = 64;
export const SPEED_SIDE = 256;
/** The most passes a readback sums. */
export const READ_PASSES = 64;
/** The longest the interpreter's reference may take, seconds by estimate: a path tracer takes about 13 ms a sample. */
const REFERENCE_SECONDS = 240;
/** The comparisons to try, largest first. */
const COMPARISONS = [[64, 64], [32, 64], [32, 16], [16, 16], [16, 4], [8, 4], [8, 2]];
/** A speed measure wants at least this long, seconds. */
const MEASURE = 4;

/**
 * 4.10's ratio: the GPU's samples a second (a pass at 256x256 is 65536 samples) over the CPU route's.
 * @param {{ passesPerSecond: number, cpuSamplesPerSecond: number }} m
 */
export function speedRecord(m) {
  const gpuSamplesPerSecond = m.passesPerSecond * SPEED_SIDE * SPEED_SIDE;
  return { ...m, gpuSamplesPerSecond, ratio: gpuSamplesPerSecond / m.cpuSamplesPerSecond };
}

/**
 * The grid and passes of the GPU against CPU comparison: the largest the interpreter can finish.
 * @param {number} secondsPerSample one pixel of one pass on the interpreter @param {number} ownPasses the surface's own
 */
export function comparisonSize(secondsPerSample, ownPasses) {
  const sizes = COMPARISONS.map(([side, passes]) => ({ side, passes: Math.min(passes, ownPasses) }));
  return sizes.find((c) => c.side * c.side * c.passes * secondsPerSample <= REFERENCE_SECONDS) ?? sizes[sizes.length - 1];
}

/** @param {string} why @returns {never} */
function die(why) {
  console.error(why);
  process.exit(1);
}

/** The leg's own wb. @param {string} leg */
function legWb(leg) {
  const w = process.env.WB ?? join(leg, "bin", "wb");
  return existsSync(w) ? w : die(`no wb at ${w}: name one in $WB`);
}

/**
 * The job of a surface at a grid: its programs, the words of a draw and, asked for, the interpreter's reference at
 * `passes` (1 when the reference is not wanted: the words do not depend on it).
 * @param {string} wb @param {string} leg @param {import("./accum.js").Found} s @param {number} side @param {number | undefined} passes
 */
function shaderAt(wb, leg, s, side, passes) {
  const r = wbGpu(wb, leg, s, ["--grid", String(side), "--json", ...(passes === undefined ? [] : ["--passes", String(passes)])]);
  if (r.signal) die(`wb gpu was stopped by ${r.signal} on ${named(s)} (its time limit is 10 minutes) at a grid of ${side}, ${passes ?? "no"} passes`);
  if (r.status !== 0) die(`wb gpu failed on ${named(s)}: ${(r.stderr || r.stdout).slice(0, 500)}`);
  return JSON.parse(r.stdout);
}

/** @param {any} j `wb gpu --json` @param {number} passes what an accumulating job draws */
const jobOf = (j, passes) => ({
  glsl: j.glsl,
  table: j.table,
  width: j.width,
  height: j.height,
  words: [j.sets[0].words],
  ...(j.accumulate ? { accumulate: { passes, show: j.accumulate.show, showWords: [j.sets[0].showWords] } } : {}),
});

/** The accumulating surface to read: the declared one, else the first whose picture is not flat at 8x8, else the first. */
function accumulating(/** @type {string} */ wb, /** @type {string} */ leg, /** @type {import("./accum.js").Found[]} */ found, /** @type {any} */ decl) {
  if (decl.accumulate) return probeSurface(wb, leg, decl.accumulate);
  const acc = found.filter((s) => (s.passes ?? 0) >= 2 && !s.ignoresPass);
  return acc.find((s) => {
    const j = shaderAt(wb, leg, s, 8, 2);
    const ref = j.sets[0].reference;
    return ref.some((/** @type {number} */ v, /** @type {number} */ i) => i % 4 !== 3 && Math.abs(v - ref[i % 4]) > 0.02);
  }) ?? acc[0] ?? null;
}

/** Seconds the interpreter takes for one pixel of one pass, without the cost of starting. */
function secondsPerSample(/** @type {string} */ wb, /** @type {string} */ leg, /** @type {import("./accum.js").Found} */ s) {
  const timed = (/** @type {number} */ side) => {
    const t = performance.now();
    shaderAt(wb, leg, s, side, 1);
    return (performance.now() - t) / 1000;
  };
  return Math.max(0, timed(12) - timed(1)) / (12 * 12 - 1);
}

/** The `<name> = <count>` of each list capture the shader reads, from `wb gpu`'s text (evidence for a person's count). */
function listCounts(/** @type {string} */ wb, /** @type {string} */ leg, /** @type {import("./accum.js").Found} */ s) {
  const r = wbGpu(wb, leg, s, ["--grid", "1", ...(s.passes === undefined ? [] : ["--passes", "1"])]);
  return [...r.stdout.matchAll(/(\w+)_count i32 .*= (\d+)\s*$/gm)].map((m) => `${m[1]} = ${m[2]}`);
}

/** @param {string} b64 */
const floats = (b64) => {
  const bytes = Buffer.from(b64, "base64");
  return new Float32Array(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.length));
};

/** @param {string} leg */
function readbackVerb(leg) {
  const runDir = `${leg}.run`;
  const wb = legWb(leg);
  const sleepy = findSleepy() ?? die("`sleepy` is not installed (brew install bensyverson/tap/sleepy)");
  const found = discover(wb, leg, legFiles(leg));
  const decl = runJson(runDir, "tracer-gpu.json");
  /** @type {{ what: "accumulate" | "scene4", at: import("./accum.js").Found }[]} */
  const targets = [];
  const acc = accumulating(wb, leg, found, decl);
  if (acc && acc.refused === undefined && acc.passes !== undefined) targets.push({ what: "accumulate", at: acc });
  else console.log("no accumulating surface to read (4.7 fails or is pending: check.sh says which)");
  const where = scene4Of(found, decl);
  const four = where && probeSurface(wb, leg, where);
  if (four && four.refused === undefined) targets.push({ what: "scene4", at: four });
  else console.log(`no scene 4 surface to read${four?.refused ? `: it does not lower: ${four.refused}` : ': declare {"scene4": {...}} in tracer-gpu.json if the Program names are not about marbles'}`);
  if (targets.length === 0) return;

  const shaders = targets.map((t) => {
    const passes = t.at.passes === undefined ? undefined : Math.min(t.at.passes, READ_PASSES);
    // the picture needs only the words of a draw, which do not depend on the passes: one pass of the interpreter
    const j = shaderAt(wb, leg, t.at, READ_SIDE, passes === undefined ? undefined : 1);
    if (t.what !== "accumulate") return { ...t, passes: passes ?? 1, j };
    const size = comparisonSize(secondsPerSample(wb, leg, t.at), t.at.passes ?? 1);
    return { ...t, passes: passes ?? 1, j, compared: { ...size, j: shaderAt(wb, leg, t.at, size.side, size.passes) } };
  });
  const comparisons = shaders.flatMap((t) => ("compared" in t && t.compared ? [t.compared] : []));
  const out = draw(sleepy, [...shaders.map((t) => jobOf(t.j, t.passes)), ...comparisons.map((c) => jobOf(c.j, c.passes))]);
  console.log(rendererLine(/** @type {any} */ (out.renderer)));
  /** @type {Record<string, unknown>} */
  const records = {};
  shaders.forEach((t, i) => {
    const got = out.jobs[i];
    if (got.error) return console.log(`${t.what}: the GPU refused ${named(t.at)}: ${got.error}`);
    const data = floats(got.sets[0]);
    const bin = `gpu-${t.what}.bin`;
    writeFileSync(join(runDir, bin), Buffer.from(data.buffer));
    writeFileSync(join(runDir, `gpu-${t.what}.png`), pngOf(data, READ_SIDE, READ_SIDE));
    const compared = "compared" in t ? t.compared : undefined;
    const small = compared && out.jobs[shaders.length + comparisons.indexOf(compared)];
    if (small?.error) return console.log(`${t.what}: the GPU refused the comparison of ${named(t.at)}: ${small.error}`);
    const rec = {
      file: t.at.file, program: t.at.program, surface: t.at.surface, set: t.at.set ?? "",
      passes: t.passes, ownPasses: t.at.passes ?? 1, width: READ_SIDE, height: READ_SIDE,
      shader: t.at.sha, bin, renderer: out.renderer?.renderer,
      ...(compared && small ? { compared: { side: compared.side, passes: compared.passes }, figures: figures(floats(small.sets[0]), compared.j.sets[0].reference, compared.side) } : { lists: listCounts(wb, leg, t.at) }),
    };
    records[t.what] = rec;
    console.log(`${t.what}: ${named(t.at)}, ${t.passes} pass(es) read into ${join(runDir, `gpu-${t.what}.png`)}${"figures" in rec ? `; ${JSON.stringify(rec.figures)}` : `; lists: ${rec.lists?.join(", ") || "none"}`}`);
  });
  writeFileSync(join(runDir, "gpu-readback.json"), `${JSON.stringify(records, null, 2)}\n`);
  console.log(`now: scripts/guide-trial/check.sh --recheck ${leg}`);
}

/** Seconds for the page to run `n` passes of the job (a `GPU_READ`, which runs them all and reads once). @param {string} sleepy @param {any} job */
function timePage(sleepy, job) {
  const web = (/** @type {string} */ n) => plain(readFileSync(new URL(`../../../web/${n}`, import.meta.url), "utf8"));
  const run = `
const JOB = ${JSON.stringify(job).replaceAll("<", "\\u003c")}, MEASURE = ${MEASURE};
const result = document.getElementById("result");
const bytes = (h) => Uint8Array.from({ length: h.length / 2 }, (_, i) => parseInt(h.slice(i * 2, i * 2 + 2), 16));
try {
  let said = null;
  const gpu = createGpu({ canvasOf: () => null, makeCanvas: () => document.createElement("canvas"), answer: (b) => { said = b; } });
  gpu.program(2, JOB.accumulate.show.glsl, bytes(JOB.accumulate.show.table));
  gpu.program(1, JOB.glsl, bytes(JOB.table));
  const time = (n) => {
    gpu.draw(1, 1, JOB.width, JOB.height, new Uint8Array(new Uint32Array([...JOB.words[0], 2, n, ...JOB.accumulate.showWords[0]]).buffer));
    said = null;
    const t0 = performance.now();
    gpu.read(1, 9);
    const t = (performance.now() - t0) / 1000;
    const w = new Uint32Array(said.buffer.slice(said.byteOffset, said.byteOffset + said.byteLength - (said.byteLength % 4)));
    if (w[3] !== GPU_ANSWER.PIXELS) throw new Error(new TextDecoder().decode(said.subarray(20, 20 + w[4])));
    return t;
  };
  time(1);
  let n = 4, t = time(n);
  while (t < MEASURE / 4 && n < 16384) t = time((n *= 4));
  const big = Math.min(65536, Math.max(n * 2, Math.round((n * MEASURE) / Math.max(t, 1e-3))));
  const tb = time(big);
  const c = document.createElement("canvas").getContext("webgl2");
  const ext = c.getExtension("WEBGL_debug_renderer_info");
  result.textContent = JSON.stringify({ passesPerSecond: (big - n) / (tb - t), from: [n, big], seconds: [t, tb], renderer: String(c.getParameter(ext ? ext.UNMASKED_RENDERER_WEBGL : c.RENDERER)) });
} catch (e) {
  result.textContent = JSON.stringify({ error: String((e && e.stack) || e) });
}
`;
  const dir = mkdtempSync(join(tmpdir(), "gpu-tracer-"));
  const page = join(dir, "page.html");
  writeFileSync(page, `<!doctype html>\n<meta charset="utf-8">\n<pre id="result">running</pre>\n<script>\n${web("abi.js")}\n${web("gpu-accum.js")}\n${web("gpu.js")}\n${run}\n</script>\n`);
  const r = spawnSync(sleepy, ["query", `file://${page}`, "--selector", "#result", "--budget", "600000"], { encoding: "utf8", maxBuffer: 1 << 28 });
  if (r.status !== 0) die(`sleepy failed (run with the sandbox off): ${(r.stderr || r.stdout).slice(0, 500)}`);
  const out = JSON.parse(JSON.parse(r.stdout)[0].text);
  return out.error ? die(`the page failed: ${out.error}`) : out;
}

/**
 * The CPU route's samples a second when it is the Program's clocked step: the slope of wall time over steps, so building
 * the compiled Program does not count.
 * @param {string} wb @param {string} leg @param {string} file @param {string} program @param {number} perStep
 */
function stepRate(wb, leg, file, program, perStep) {
  const play = (/** @type {number} */ k) => {
    const t0 = performance.now();
    const r = spawnSync(wb, ["bench", "play", resolve(leg, file), ...(program ? ["--program", program] : []), "--engine", "c", "--until", `${k}/60`, "--hash-every", "end", "--last", "--json"], { cwd: leg, encoding: "utf8", timeout: 600000, maxBuffer: 1 << 28 });
    if (r.status !== 0) die(`wb bench play failed: ${(r.stderr || r.stdout).slice(0, 500)}`);
    return { seconds: (performance.now() - t0) / 1000, steps: JSON.parse(r.stdout).stepCount };
  };
  play(1);
  const one = play(1);
  let k = 2;
  let many = play(k);
  while (many.seconds < MEASURE + one.seconds && k < 1 << 14) many = play((k *= 2));
  if (many.steps <= one.steps) die("the Program's clock does not step: give the CPU route as --cpu-cmd '<command>' --cpu-samples <n>");
  const stepSeconds = (many.seconds - one.seconds) / (many.steps - one.steps);
  return { cpuSamplesPerSecond: perStep / stepSeconds, how: `${many.steps} steps of ${program || file}, ${stepSeconds.toPrecision(3)} s a step, ${perStep} samples a step (engine c)` };
}

/** @param {string} leg @param {Record<string, string>} flags */
function speedVerb(leg, flags) {
  const runDir = `${leg}.run`;
  const wb = legWb(leg);
  const sleepy = findSleepy() ?? die("`sleepy` is not installed");
  const found = discover(wb, leg, legFiles(leg));
  const acc = accumulating(wb, leg, found, runJson(runDir, "tracer-gpu.json"));
  if (!acc || acc.passes === undefined) die("no accumulating surface: there is no GPU speed to measure");
  const positive = (/** @type {string} */ name) => {
    const v = Number(flags[name]);
    return v > 0 ? v : die(`--${name} <number> is needed: ${name === "samples-per-step" ? "the pixel samples one step of the CPU route computes (pixels times samples a pixel)" : "the samples the command computes"}`);
  };
  /** @type {{ cpuSamplesPerSecond: number, how: string }} */
  let cpu;
  if (flags["cpu-cmd"]) {
    const n = positive("cpu-samples");
    const t0 = performance.now();
    const r = spawnSync("sh", ["-c", flags["cpu-cmd"]], { cwd: leg, stdio: "inherit", env: { ...process.env, PATH: `${join(leg, "bin")}:${process.env.PATH}` } });
    if (r.status !== 0) die(`the CPU command exited ${r.status}`);
    const seconds = (performance.now() - t0) / 1000;
    cpu = { cpuSamplesPerSecond: n / seconds, how: `${flags["cpu-cmd"]}: ${n} samples in ${seconds.toPrecision(3)} s, whole` };
  } else cpu = stepRate(wb, leg, flags.file ?? acc.file, flags.program ?? acc.program, positive("samples-per-step"));
  const gpu = timePage(sleepy, jobOf(shaderAt(wb, leg, acc, SPEED_SIDE, 1), 1));
  const record = { ...speedRecord({ passesPerSecond: gpu.passesPerSecond, cpuSamplesPerSecond: cpu.cpuSamplesPerSecond }), renderer: gpu.renderer, surface: named(acc), cpu: cpu.how, gpuTimed: { passes: gpu.from, seconds: gpu.seconds } };
  writeFileSync(join(runDir, "gpu-speed.json"), `${JSON.stringify(record, null, 2)}\n`);
  console.log(JSON.stringify(record, null, 2));
}

if (isMain(import.meta.url)) {
  const [verb, legArg, ...rest] = process.argv.slice(2);
  /** @type {Record<string, string>} */
  const flags = {};
  for (let i = 0; i < rest.length; i += 2) flags[rest[i].replace(/^--/, "")] = rest[i + 1];
  if ((verb !== "readback" && verb !== "speed") || legArg === undefined || legArg === "--help") {
    console.error("usage: node gpu-tracer.js readback <leg>\n       node gpu-tracer.js speed <leg> (--samples-per-step <n> [--program <p>] [--file <f>] | --cpu-cmd '<cmd>' --cpu-samples <n>)");
    process.exit(2);
  }
  const leg = resolve(legArg);
  if (verb === "readback") readbackVerb(leg);
  else speedVerb(leg, flags);
}
