// The driver of the GPU parity check: it runs `wb gpu` for the shader and the reference, draws the shader in a page that
// holds the real web/gpu.js (through `sleepy`, a headless WebKit with WebGL2), and hands the floats back to
// `wb gpu --readback`, which holds them to the kit's figure. Every decision (the figure, the worst pixel, where a color
// came from) is Rust's (crates/bench-gpu/src/compare.rs); this file only moves bytes.

import { spawnSync } from "node:child_process";
import { runPage } from "../host-conformance/engines.js";
import { GPU_FLAGS } from "../host-conformance/chromium.js";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** @typedef {{ name: string, file: string, grid: string, sets: string[], view?: string, passes?: number, figure?: { tolerance: number, reason: string } }} Case a recorded case; `passes` marks an accumulating surface and says how many passes the check sums (`wb gpu --passes`) */
/** @typedef {{ glsl: string, table: string, width: number, height: number, sets: { label: string, words: number[], showWords?: number[], reference: number[] }[], accumulate?: { passes: number, show: { glsl: string, table: string } } }} Shader what `wb gpu --json` says of a case (the fields this file reads): for an accumulating surface `glsl`, `table` and `words` are the pass program's */
/** @typedef {Omit<Shader, "sets"> & { sets: Omit<Shader["sets"][number], "reference">[] }} Program a `Shader` without the reference: all a draw needs */
/** @typedef {{ vendor: string, renderer: string, version: string, floatReadback: boolean }} Renderer */
/** @typedef {{ id: number, error: string | null, sets: string[] }} Drawn one job's answer: the base64 of each set's RGBA32F floats */

/** The repository root. */
export const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const FALLBACK = "/opt/homebrew/bin/sleepy";

/**
 * The `wb` binary, built from this checkout: `WB` names one, else the release core, then `cargo build --release -p wb-cli`, and the target folder's release build.
 * @returns {string}
 */
export function findWb() {
  if (process.env.WB) return process.env.WB;
  // Release: the interpreter's reference of the fields sketches takes about 17 minutes in a debug build.
  // The core first: a release wb refuses to embed a core whose source stamp is stale (crates/wb-cli/build.rs).
  const core = spawnSync("cargo", ["build", "--release", "--quiet", "--target", "wasm32-unknown-unknown", "-p", "wb-wasm"], { cwd: ROOT, encoding: "utf8" });
  if (core.status !== 0) throw new Error(`cargo build of the release core failed (exit ${core.status}): ${core.stderr.slice(0, 500)}`);
  const built = spawnSync("cargo", ["build", "--release", "--quiet", "-p", "wb-cli"], { cwd: ROOT, encoding: "utf8" });
  if (built.status !== 0) throw new Error(`cargo build --release -p wb-cli failed (exit ${built.status}): ${built.stderr.slice(0, 500)}`);
  return join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "release", "wb");
}

/**
 * Runs `wb <args>`.
 * @param {string} wb
 * @param {string[]} args
 * @returns {{ status: number, stdout: string, stderr: string }}
 */
export function runWb(wb, args) {
  const r = spawnSync(wb, args, { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 30 });
  if (r.error) throw r.error;
  return { status: r.status ?? 5, stdout: r.stdout, stderr: r.stderr };
}

/**
 * A case's grid as `<w>x<h>`: `--grid`'s bare size is a square.
 * @param {string} grid
 * @returns {string}
 */
export function gridLabel(grid) {
  return grid.includes("x") ? grid : `${grid}x${grid}`;
}

/**
 * The `wb gpu` arguments of a case, without what the mode adds (`--json`, `--readback`).
 * @param {Case} c
 * @returns {string[]}
 */
export function caseArgs(c) {
  const args = ["gpu", c.file, "--grid", c.grid];
  if (c.view) args.push("--view", c.view);
  if (c.passes !== undefined) args.push("--passes", String(c.passes));
  for (const s of c.sets) args.push("--set", s);
  if (c.figure) args.push("--tolerance", String(c.figure.tolerance), "--reason", c.figure.reason);
  return args;
}

/**
 * The line of `cli.js pixel`: `<file.bench> --grid <n> --pixel <i>,<j> [--set <p>=<v>,...]...` as a case (the shader to draw) and
 * the pixel to trace. Every other check (the pixel inside the grid, the sets) is `wb gpu`'s.
 * @param {string[]} args
 * @returns {{ case: Case, pixel: string }}
 */
export function parsePixel(args) {
  /** @type {string[]} */
  const words = [];
  /** @type {string[]} */
  const sets = [];
  /** @type {string | undefined} */
  let grid;
  /** @type {string | undefined} */
  let pixel;
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    const value = () => {
      const v = args[++i];
      if (v === undefined || v.startsWith("--")) throw new Error(`${a} needs a value`);
      return v;
    };
    if (a === "--grid") grid = value();
    else if (a === "--pixel") pixel = value();
    else if (a === "--set") sets.push(value());
    else if (a.startsWith("--")) throw new Error(`${a} is not a flag of \`pixel\``);
    else words.push(a);
  }
  if (words.length !== 1) throw new Error("`pixel` takes one .bench file");
  if (grid === undefined) throw new Error("`pixel` needs --grid <n>|<w>x<h>");
  if (pixel === undefined) throw new Error("`pixel` needs --pixel <i>,<j>");
  return { case: { name: "pixel", file: words[0], grid, sets }, pixel };
}

/**
 * What `wb gpu --json` says of a case.
 * @param {string} wb
 * @param {Case} c
 * @returns {Shader}
 */
export function shaderOf(wb, c) {
  return gpuJson(wb, c, []);
}

/**
 * `shaderOf` without the interpreter's reference, for a caller that only draws: `compareReadback` computes the reference,
 * so asking for it here too computes it twice (minutes on the data-texture cases).
 * @param {string} wb
 * @param {Case} c
 * @returns {Program}
 */
export function programOf(wb, c) {
  return gpuJson(wb, c, ["--no-reference"]);
}

/**
 * @param {string} wb
 * @param {Case} c
 * @param {string[]} more
 */
function gpuJson(wb, c, more) {
  const r = runWb(wb, [...caseArgs(c), "--json", ...more]);
  if (r.status !== 0) throw new Error(`wb gpu failed for ${c.name} (exit ${r.status}): ${r.stderr || r.stdout}`.slice(0, 800));
  return JSON.parse(r.stdout);
}

/**
 * The `sleepy` binary, or null when there is none on `PATH` or at Homebrew's default.
 * @returns {string | null}
 */
export function findSleepy() {
  const probe = spawnSync("sleepy", ["--version"], { encoding: "utf8" });
  if (!probe.error && probe.status === 0) return "sleepy";
  return existsSync(FALLBACK) ? FALLBACK : null;
}

/**
 * Text as plain script: no imports, no `export`, so a page can load it from `file://`, where module imports are refused.
 * @param {string} text
 * @returns {string}
 */
export function plain(text) {
  return text
    .split("\n")
    .filter((l) => !/^import .* from ".*";$/.test(l))
    .map((l) => l.replace(/^export /, ""))
    .join("\n");
}

/** @param {string} name */
const web = (name) => readFileSync(join(ROOT, "web", name), "utf8");

/**
 * One job for the page: a program and the words of each set drawn with it. An accumulating surface's job also has its show program, its
 * passes and each set's show words (`GpuTable.accumulates`: a draw is the pass program's words, the show's id, the passes, then the show's words).
 * @typedef {{ glsl: string, table: string, width: number, height: number, words: number[][], accumulate?: { passes: number, show: { glsl: string, table: string }, showWords: number[][] } }} Job
 */

/**
 * The page that runs `jobs` with the real web/gpu.js at load and writes the verdict into `#result` (JSON: the renderer, and per job its error or the base64 of each set's floats).
 * @param {Job[]} jobs
 * @returns {string}
 */
export function pageHtml(jobs) {
  const run = `
const JOBS = ${JSON.stringify(jobs).replaceAll("<", "\\u003c")};
const answers = [];
function readAnswer(bytes) {
  const w = new Uint32Array(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength - (bytes.byteLength % 4)));
  if (w[3] === GPU_ANSWER.PIXELS) return { tag: w[2], width: w[4], height: w[5], data: new Float32Array(w.buffer, 28, w[6]) };
  return { tag: w[2], kind: w[3], log: new TextDecoder().decode(bytes.subarray(20, 20 + w[4])) };
}
function base64(f) {
  const u = new Uint8Array(f.buffer, f.byteOffset, f.byteLength);
  let s = "";
  for (let i = 0; i < u.length; i += 0x8000) s += String.fromCharCode.apply(null, Array.from(u.subarray(i, i + 0x8000)));
  return btoa(s);
}
function bytesOfHex(h) {
  const out = new Uint8Array(h.length / 2);
  for (let i = 0; i < out.length; i++) out[i] = parseInt(h.slice(i * 2, i * 2 + 2), 16);
  return out;
}
function rendererInfo() {
  const gl = document.createElement("canvas").getContext("webgl2");
  if (!gl) return null;
  const ext = gl.getExtension("WEBGL_debug_renderer_info");
  return {
    vendor: String(ext ? gl.getParameter(ext.UNMASKED_VENDOR_WEBGL) : gl.getParameter(gl.VENDOR)),
    renderer: String(ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER)),
    version: String(gl.getParameter(gl.VERSION)),
    floatReadback: !!gl.getExtension("EXT_color_buffer_float"),
  };
}
// data-done: the Chromium engine of the shared driver reads the element only once the page marks it finished
// (scripts/host-conformance/README.md); sleepy's query ignores it.
const result = document.getElementById("result");
try {
  const gpu = createGpu({ canvasOf: () => null, makeCanvas: () => document.createElement("canvas"), answer: (b) => answers.push(readAnswer(b)) });
  const jobs = JOBS.map((job, j) => {
    const id = j + 1;
    const showId = 1000000 + j;
    if (job.accumulate) gpu.program(showId, job.accumulate.show.glsl, bytesOfHex(job.accumulate.show.table));
    gpu.program(id, job.glsl, bytesOfHex(job.table));
    const failed = answers.find((a) => a.tag === id || a.tag === showId);
    if (failed) return { id, error: failed.log, sets: [] };
    const sets = job.words.map((words, s) => {
      const node = j * 1000 + s + 1, tag = 100000 + node;
      const all = job.accumulate ? [...words, showId, job.accumulate.passes, ...job.accumulate.showWords[s]] : words;
      gpu.draw(id, node, job.width, job.height, new Uint8Array(new Uint32Array(all).buffer));
      gpu.read(node, tag);
      const got = answers.find((a) => a.tag === tag);
      return got && got.data ? base64(got.data) : "ERROR " + (got ? got.log : "no answer");
    });
    const bad = sets.find((s) => s.startsWith("ERROR "));
    return { id, error: bad ?? null, sets: bad ? [] : sets };
  });
  result.textContent = JSON.stringify({ renderer: rendererInfo(), jobs });
  result.setAttribute("data-done", "ok");
} catch (err) {
  result.textContent = JSON.stringify({ renderer: null, error: String((err && err.stack) || err), jobs: [] });
  result.setAttribute("data-done", "ok");
}
`;
  return `<!doctype html>
<meta charset="utf-8">
<pre id="result">running</pre>
<script>
${plain(web("abi.js"))}
${plain(web("gpu-accum.js"))}
${plain(web("gpu.js"))}
${run}
</script>
`;
}

/**
 * The page's own answer text as `{ renderer, jobs }`, or a throw naming the console when the page never finished.
 * @param {import("../host-conformance/types.js").PageRun} got
 */
function answerOf(got) {
  if (got.failed) throw new Error(`the page failed: ${got.text}`);
  if (typeof got.text !== "string" || got.text === "running") throw new Error("the page's script did not run to its end");
  const out = JSON.parse(got.text);
  if (out.error) throw new Error(`the page failed: ${out.error}`);
  return out;
}

/**
 * Draws `jobs` in the Chrome engine of the shared driver (a Chromium-family browser, `--headless` without `--disable-gpu`, so it
 * gets WebGL2: scripts/host-conformance/README.md). The same page and the same answer as `draw`, which stays on sleepy.
 * Needs the sandbox off.
 * @param {Job[]} jobs
 * @param {{ timeoutMs?: number }} [options]
 * @returns {Promise<{ renderer: Renderer | null, jobs: Drawn[] }>}
 */
export async function drawChromium(jobs, options = {}) {
  const got = await runPage("chromium", { html: pageHtml(jobs) }, { flags: GPU_FLAGS, timeoutMs: options.timeoutMs ?? 300000 });
  return answerOf(got);
}

/**
 * Draws `jobs` in sleepy and gives the renderer and each job's floats. Needs the sandbox off.
 * @param {string} sleepy
 * @param {Job[]} jobs
 * @returns {{ renderer: Renderer | null, jobs: Drawn[] }}
 */
export function draw(sleepy, jobs) {
  const dir = mkdtempSync(join(tmpdir(), "gpu-parity-"));
  const page = join(dir, "page.html");
  writeFileSync(page, pageHtml(jobs));
  const r = spawnSync(sleepy, ["query", `file://${page}`, "--selector", "#result", "--budget", "600000"], { encoding: "utf8", maxBuffer: 1 << 30 });
  if (r.status !== 0) throw new Error(`sleepy query failed (exit ${r.status}): ${(r.stderr || r.stdout).slice(0, 500)}. Inside the sandbox sleepy's directory is unreadable: run with the sandbox off.`);
  const text = JSON.parse(r.stdout)[0]?.text;
  if (typeof text !== "string" || text === "running") throw new Error("the page's script did not run to its end");
  const out = JSON.parse(text);
  if (out.error) throw new Error(`the page failed: ${out.error}`);
  return out;
}

/**
 * Whether the page can run here: sleepy exists and gets WebGL2 with float readback.
 * @returns {{ ok: true, sleepy: string, renderer: Renderer } | { ok: false, why: string }}
 */
export function probe() {
  const sleepy = findSleepy();
  if (!sleepy) return { ok: false, why: "`sleepy` is not installed (brew install bensyverson/tap/sleepy), so the GPU half cannot run" };
  try {
    const { renderer } = draw(sleepy, []);
    if (!renderer) return { ok: false, why: "the page got no WebGL2 context" };
    if (!renderer.floatReadback) return { ok: false, why: `${renderer.renderer} has no EXT_color_buffer_float, so pixels cannot be read back as floats` };
    return { ok: true, sleepy, renderer };
  } catch (e) {
    return { ok: false, why: `sleepy could not run the page: ${/** @type {Error} */ (e).message}` };
  }
}

/** @param {Renderer} r */
export const rendererLine = (r) => `renderer: ${r.renderer} (vendor ${r.vendor}, ${r.version}, float readback ${r.floatReadback ? "yes" : "no"})`;

const SOFTWARE = /swiftshader|llvmpipe|softpipe|software/i;

/**
 * Whether a renderer is a software rasterizer (SwiftShader, llvmpipe) rather than a GPU's driver. A result on one is a
 * conformance result for the shader's math; it is not a statement about any GPU.
 * @param {Renderer} r
 */
export const softwareRenderer = (r) => SOFTWARE.test(`${r.vendor} ${r.renderer}`);

/**
 * The renderer line with the software flag, for runs whose renderer may be software (the Chrome half).
 * @param {Renderer} r
 */
export const rendererLineWithSoftware = (r) => `${rendererLine(r)}, software rasterizer ${softwareRenderer(r) ? "yes" : "no"}`;

/**
 * The bytes of the floats a page handed back: little-endian f32, the file `wb gpu --readback` reads.
 * @param {string[]} sets base64 per set
 * @returns {Buffer}
 */
export function readbackBytes(sets) {
  return Buffer.concat(sets.map((s) => Buffer.from(s, "base64")));
}

/**
 * Holds one readback to a case's reference with `wb gpu --readback`.
 * @param {string} wb
 * @param {Case} c
 * @param {Buffer} bytes
 * @param {string[]} [more] flags for the verb besides the readback (`--pixel <i>,<j>` reports one pixel's trace beside the GPU's value)
 * @returns {{ ok: boolean, status: number, text: string }}
 */
export function compareReadback(wb, c, bytes, more = []) {
  const dir = mkdtempSync(join(tmpdir(), "gpu-parity-"));
  const file = join(dir, `${c.name}.bin`);
  writeFileSync(file, bytes);
  const r = runWb(wb, [...caseArgs(c), ...more, "--readback", file]);
  return { ok: r.status === 0, status: r.status, text: r.status === 0 || r.status === 1 ? r.stdout : r.stderr || r.stdout };
}

/**
 * Whether a comparison found the readback outside the figure. Only `wb gpu`'s own verdict (exit 1) says so: a comparison that
 * could not be made (a readback of the wrong size, a file that does not check) is no evidence of a fault, so it throws.
 * @param {{ ok: boolean, status: number, text: string }} r
 * @returns {boolean}
 */
export function outsideFigure(r) {
  if (r.status === 0) return false;
  if (r.status === 1) return true;
  throw new Error(`wb gpu did not compare (exit ${r.status}): ${r.text.slice(0, 400)}`);
}

/**
 * A shader's job for the page.
 * @param {Program} s
 * @param {string} [glsl] the text to draw instead of the shader's own (a planted fault)
 * @returns {Job}
 */
export function jobOf(s, glsl) {
  const job = { glsl: glsl ?? s.glsl, table: s.table, width: s.width, height: s.height, words: s.sets.map((x) => x.words) };
  if (!s.accumulate) return job;
  return { ...job, accumulate: { passes: s.accumulate.passes, show: s.accumulate.show, showWords: s.sets.map((x) => x.showWords ?? []) } };
}

/**
 * Each case's drawn floats held to its reference. A drawn job's error is a failure of the case, not of the comparison.
 * @param {string} wb
 * @param {Case[]} cases
 * @param {{ renderer: Renderer | null, jobs: Drawn[] }} drawn
 * @param {(bytes: Buffer) => Buffer} [plant] corrupts the bytes before the comparison (a planted fault, to see the check go red)
 * @returns {{ case: Case, ok: boolean, text: string }[]}
 */
function compareDrawn(wb, cases, drawn, plant) {
  return cases.map((c, i) => {
    const d = drawn.jobs[i];
    if (d.error) return { case: c, ok: false, text: `the GPU did not draw ${c.name}: ${d.error}\n` };
    const r = compareReadback(wb, c, (plant ?? ((b) => b))(readbackBytes(d.sets)));
    return { case: c, ok: r.ok, text: r.text };
  });
}

/**
 * Every case: the shader from `wb gpu`, one page for all of them, then each readback held to its reference.
 * @param {string} wb
 * @param {string} sleepy
 * @param {Case[]} cases
 * @returns {{ renderer: Renderer | null, results: { case: Case, ok: boolean, text: string }[] }}
 */
export function runCases(wb, sleepy, cases) {
  const shaders = cases.map((c) => programOf(wb, c));
  const drawn = draw(sleepy, shaders.map((s) => jobOf(s)));
  return { renderer: drawn.renderer, results: compareDrawn(wb, cases, drawn) };
}

/**
 * Every case on the Chrome engine: the same shaders, the same page and the same figure as `runCases`.
 * @param {string} wb
 * @param {Case[]} cases
 * @param {{ timeoutMs?: number, plant?: (bytes: Buffer) => Buffer }} [options]
 * @returns {Promise<{ renderer: Renderer | null, results: { case: Case, ok: boolean, text: string }[] }>}
 */
export async function runCasesChromium(wb, cases, options = {}) {
  const shaders = cases.map((c) => programOf(wb, c));
  const drawn = await drawChromium(shaders.map((s) => jobOf(s)), options);
  return { renderer: drawn.renderer, results: compareDrawn(wb, cases, drawn, options.plant) };
}
