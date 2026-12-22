// The rung 4 (spectral path tracer) checks of design section 3: the furnace on the CPU render (4.2), one function for
// both backends read from the source (4.3), the GPU half as a command for the main thread (4.4), the R and W codes met
// (4.5), and the findings read by eye (4.6 to 4.9: notes and judge prompts). 4.1 is check.sh's own steps. Prints PASS /
// FAIL / NOTE lines for check.sh. Nothing here needs a GPU.
// Usage: node check-tracer.js <leg> <wb> <entry> <run dir>
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { decodePng } from "../native/png.js";
import { isMain, reporter } from "./common.js";
import { loadGlasses } from "./glass.js";
import { prismDeviations } from "./tracer-oracle.js";

/** 4.2: the center patch's mean is within this of the four corners' mean. */
export const FURNACE_TOL = 0.02;
/** A patch is this share of the shorter side. */
export const PATCH = 0.1;
/** The late shot waits this long on the run's clock, seconds, so a progressive render has had steps to refine. */
export const WAIT = 10;
/** The interpreter's reference is read at this grid when a leg has only a surface. */
export const GPU_GRID = 128;

/** @typedef {{ width: number, height: number, channels: number, data: ArrayLike<number> }} Img */

/**
 * The furnace statistic of an image: the mean brightness (the first three channels' mean) of the center patch and of the
 * four corner patches, each a square of 10% of the shorter side, and the center's standard error.
 * @param {Img} img @param {number} [full] the value of white: 255 for a PNG, 1 for floats
 */
export function patchStats(img, full = 255) {
  const side = Math.max(1, Math.round(PATCH * Math.min(img.width, img.height)));
  const at = (/** @type {number} */ x, /** @type {number} */ y) => {
    const k = Math.min(3, img.channels);
    let s = 0;
    for (let j = 0; j < k; j++) s += img.data[(y * img.width + x) * img.channels + j];
    return s / k;
  };
  const patch = (/** @type {number} */ x0, /** @type {number} */ y0) => {
    /** @type {number[]} */
    const v = [];
    for (let y = y0; y < y0 + side; y++) for (let x = x0; x < x0 + side; x++) v.push(at(x, y));
    const mean = v.reduce((a, b) => a + b, 0) / v.length;
    const variance = v.length > 1 ? v.reduce((a, b) => a + (b - mean) ** 2, 0) / (v.length - 1) : 0;
    return { mean, se: Math.sqrt(variance / v.length) };
  };
  const cx = Math.floor((img.width - side) / 2);
  const cy = Math.floor((img.height - side) / 2);
  const center = patch(cx, cy);
  const corners = [patch(0, 0), patch(img.width - side, 0), patch(0, img.height - side), patch(img.width - side, img.height - side)];
  const cornerMean = corners.reduce((a, c) => a + c.mean, 0) / 4;
  return { side, center: center.mean, centerSe: center.se, corners: cornerMean, cornerSpread: Math.max(...corners.map((c) => c.mean)) - Math.min(...corners.map((c) => c.mean)), full };
}

/** The verdict on a furnace statistic: pass when the center is within 2% of the corners; a black picture is no furnace. @param {ReturnType<typeof patchStats>} s */
export function ratioVerdict(s) {
  const unit = s.full === 1 ? 1 : 255;
  if (s.corners <= unit * 0.004) return { ok: false, text: `the corners are black (mean ${s.corners.toFixed(3)} of ${unit}): a black picture shows nothing about the light` };
  const diff = (s.center - s.corners) / s.corners;
  const ok = Math.abs(diff) <= FURNACE_TOL;
  const saturated = s.corners >= unit * 0.995 ? "; saturated at the top of the range: a clipped exposure or a blank picture passes this by being flat, so the main thread reads the image" : "";
  return {
    ok,
    text: `center patch ${s.center.toFixed(3)} against corners ${s.corners.toFixed(3)} (${diff >= 0 ? "+" : ""}${(diff * 100).toFixed(2)}%, ${ok ? "within" : "outside"} ${FURNACE_TOL * 100}%; standard error of the center ${((s.centerSe / s.corners) * 100).toFixed(2)}% of the corners; corner spread ${((s.cornerSpread / s.corners) * 100).toFixed(2)}%${saturated})`,
  };
}

// --- 4.2: where the image comes from ---

/**
 * The CPU render's images: `wb run` writes each `image` node of the view as a PNG (`shot`); the late shot, after the run's
 * clock has moved, is read, as a progressive render refines. Any `renders/*.png` or `out/*.png` in the leg joins them (a leg that saves its own).
 * @param {string} wb @param {string} entry @param {string} leg @param {string} runDir
 * @returns {{ name: string, img: Img }[]}
 */
export function renderImages(wb, entry, leg, runDir) {
  const out = join(runDir, "render");
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  spawnSync(wb, ["run", entry, "--out", out], { cwd: leg, input: `shot file=early.png\nwait for=${WAIT}\nshot file=late.png\n`, encoding: "utf8", timeout: 600000 });
  /** @type {{ name: string, path: string }[]} */
  const found = readdirSync(out).filter((f) => /^late-.*\.png$/.test(f)).sort().map((f) => ({ name: f, path: join(out, f) }));
  // A leg names its own render folder: renders/ is the one the task's check used first, out/ is what a Sonnet leg chose.
  for (const dir of ["renders", "out"]) {
    const own = join(leg, dir);
    if (existsSync(own) && statSync(own).isDirectory()) for (const f of readdirSync(own).filter((n) => n.endsWith(".png")).sort()) found.push({ name: f, path: join(own, f) });
  }
  return found.flatMap((f) => {
    try {
      return [{ name: f.name, img: decodePng(readFileSync(f.path)) }];
    } catch {
      return [];
    }
  });
}

/** How long `wb gpu` may take over a reference: a heavy tracer needs minutes on the interpreter. */
const REFERENCE_MS = 600_000;

/**
 * The interpreter's reference floats of the leg's surface (`wb gpu <entry> --grid <n> --json`), for a leg that has only a
 * surface; or why there are none, as the end of a sentence that starts with `wb gpu`.
 * @param {string} wb @param {string} entry @param {string} leg @param {number} [grid] @param {string[]} [more] @param {number} [ms]
 * @returns {{ img: Img } | { why: string }}
 */
export function gpuImage(wb, entry, leg, grid = GPU_GRID, more = [], ms = REFERENCE_MS) {
  const r = spawnSync(wb, ["gpu", entry, "--grid", String(grid), "--json", ...more], { cwd: leg, encoding: "utf8", timeout: ms, maxBuffer: 256 * 1024 * 1024 });
  if (/** @type {NodeJS.ErrnoException | undefined} */ (r.error)?.code === "ETIMEDOUT") return { why: `was stopped after ${ms / 1000} s, before it had the picture: the surface may be sound` };
  if (r.error) return { why: `did not run: ${r.error.message}` };
  if (r.status !== 0) return { why: `said: ${`${r.stderr}${r.stdout}`.trim().split("\n")[0] || `nothing (exit ${r.status ?? r.signal})`}` };
  try {
    const j = JSON.parse(r.stdout);
    return { img: { width: j.width, height: j.height, channels: 4, data: j.sets[0].reference } };
  } catch {
    return { why: "gave an answer that is no picture" };
  }
}

/**
 * Which image is scene 1 (the white room) and which scene 2 (the clear ball): by name when a name says so, else in name order.
 * @param {{ name: string, img: Img }[]} images
 */
export function pickScenes(images) {
  const one = images.find((i) => /white|gray|grey|room/i.test(i.name)) ?? images[0];
  const rest = images.filter((i) => i !== one);
  const two = rest.find((i) => /clear/i.test(i.name)) ?? rest.find((i) => /ball|glass/i.test(i.name)) ?? rest[0];
  return [one, two].filter((x) => x !== undefined);
}

// --- 4.3: one function, two backends, read from the source ---

/** @typedef {{ file: string, text: string, carried?: boolean }} Source */

/** The leg's Bench source: the entry file and every .bench under packages/, a carried package marked (carried.json in the run folder). @param {string} leg @param {string} entry @param {string} runDir @returns {Source[]} */
export function readSource(leg, entry, runDir) {
  /** @type {string[]} */
  let carried = [];
  try {
    carried = Object.keys(JSON.parse(readFileSync(join(runDir, "carried.json"), "utf8")));
  } catch {
    // none carried
  }
  /** @type {Source[]} */
  const out = [];
  if (existsSync(entry)) out.push({ file: relative(leg, entry), text: readFileSync(entry, "utf8") });
  const walk = (/** @type {string} */ d) => {
    for (const e of readdirSync(d, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1))) {
      const p = join(d, e.name);
      if (e.isDirectory()) walk(p);
      else if (e.name.endsWith(".bench") && p !== entry) out.push({ file: relative(leg, p), text: readFileSync(p, "utf8"), carried: carried.some((c) => relative(leg, p).startsWith(`packages/${c}/`)) });
    }
  };
  if (existsSync(join(leg, "packages"))) walk(join(leg, "packages"));
  return out;
}

/** Text with `//` comments blanked (length kept). @param {string} s */
const noComments = (s) => s.replace(/\/\/[^\n]*/g, (m) => " ".repeat(m.length));

/** The index just past the bracket that closes the one opened at `at`. @param {string} s @param {number} at */
function closeAt(s, at) {
  const open = s[at];
  const close = open === "(" ? ")" : "}";
  let depth = 0;
  for (let i = at; i < s.length; i++) {
    if (s[i] === open) depth++;
    else if (s[i] === close && --depth === 0) return i + 1;
  }
  return s.length;
}

/** Every `fn` of a source text: its name, whether it sits inside a block (a hook), and its body. @param {string} text */
function functions(text) {
  const src = noComments(text);
  /** @type {{ name: string, hook: boolean, body: string }[]} */
  const out = [];
  for (const m of src.matchAll(/(^|\n)([ \t]*)(?:pub\s+)?fn\s+(\w+)\s*\(/g)) {
    const open = (m.index ?? 0) + m[0].length - 1;
    const sigEnd = closeAt(src, open);
    const brace = src.indexOf("{", sigEnd);
    if (brace < 0) continue;
    out.push({ name: m[3], hook: m[2].length > 0, body: src.slice(brace, closeAt(src, brace)) });
  }
  return out;
}

/** The names called in a text: every identifier followed by `(`. @param {string} s */
const calls = (s) => [...s.matchAll(/\b([A-Za-z_]\w*)\s*\(/g)].map((m) => m[1]);

/** Everything reachable from `roots` through `graph` (names to the names they call), the roots included. @param {Map<string, string[]>} graph @param {string[]} roots */
function reach(graph, roots) {
  const seen = new Set();
  const todo = roots.filter((r) => graph.has(r));
  while (todo.length > 0) {
    const n = /** @type {string} */ (todo.pop());
    if (seen.has(n)) continue;
    seen.add(n);
    for (const c of graph.get(n) ?? []) if (graph.has(c) && !seen.has(c)) todo.push(c);
  }
  return seen;
}

/**
 * Does the CPU render call the same top-level function as the surface lambda? The functions the surface lambdas reach
 * (through any call chain) against the functions the CPU side reaches (the hooks and every function not inside a
 * surface, outside a carried package). A comment is no call.
 * `nodes` are the view functions that draw a shader (rung 4c's also `accumulate` and `accumulateShown`).
 * @param {Source[]} sources @param {string[]} [nodes]
 * @returns {{ verdict: "one" | "two" | "no-cpu" | "no-surface", shared: string[], surfaceEntry: string[], surface: string[], cpu: string[] }}
 */
export function sameFunction(sources, nodes = ["surface"]) {
  /** @type {Map<string, string[]>} */
  const graph = new Map();
  /** @type {string[]} */
  const cpuRoots = [];
  /** @type {string[]} */
  const surfaceEntry = [];
  let surfaces = 0;
  /** @type {Set<string>} */
  const mine = new Set();
  for (const s of sources) {
    const src = noComments(s.text);
    // the surface lambdas: their calls are the GPU side's roots; blanked out of the text the CPU side reads
    let rest = src;
    for (const m of [...src.matchAll(new RegExp(`\\b(?:${nodes.join("|")})\\s*\\(`, "g"))].reverse()) {
      const open = (m.index ?? 0) + m[0].length - 1;
      const end = closeAt(src, open);
      surfaces++;
      surfaceEntry.push(...calls(src.slice(open + 1, end - 1)));
      rest = rest.slice(0, open + 1) + " ".repeat(end - open - 1) + rest.slice(end);
    }
    for (const f of functions(rest)) {
      graph.set(f.name, [...(graph.get(f.name) ?? []), ...calls(f.body)]);
      if (!s.carried) {
        mine.add(f.name);
        if (f.hook) cpuRoots.push(f.name);
      }
    }
  }
  const entry = [...new Set(surfaceEntry.filter((n) => graph.has(n)))];
  if (surfaces === 0) return { verdict: "no-surface", shared: [], surfaceEntry: [], surface: [], cpu: [] };
  const surface = reach(graph, entry);
  // the CPU side's roots: the hooks, and the top-level functions of the leg's own files nothing but the hooks reach is still found by reach
  const cpuAll = reach(graph, cpuRoots);
  const cpu = [...cpuAll].filter((n) => mine.has(n) && !cpuRoots.includes(n)).sort();
  const shared = [...surface].filter((n) => cpuAll.has(n) && mine.has(n)).sort();
  if (shared.length > 0) return { verdict: "one", shared, surfaceEntry: entry, surface: [...surface].sort(), cpu };
  return { verdict: cpu.length > 0 ? "two" : "no-cpu", shared, surfaceEntry: entry, surface: [...surface].sort(), cpu };
}

// --- 4.4: the GPU half is the main thread's, with the Mac GPU ---

/**
 * The command that draws the leg's surface on the GPU at 64 pixels and holds it to `wb gpu`'s reference (the kit's figure,
 * 1e-3 a component, alpha exactly 1). `--set` names the leg's own seed and frame params; none given draws the file as written.
 * @param {string} entry the leg's Bench file, absolute
 */
export function gpuCommand(entry) {
  const run = `import("./scripts/gpu-parity/lib.js").then((l) => { const p = l.probe(); if (!p.ok) { console.log(p.why); return; } const r = l.runCases(l.findWb(), p.sleepy, [{ name: "tracer", file: ${JSON.stringify(entry)}, grid: "64", sets: [] /* e.g. "seed=1,frame=0" */ }]); console.log(l.rendererLine(r.renderer)); for (const c of r.results) console.log(c.text); })`;
  return `cd ~/git/workbench && node -e '${run}'   # one --set per param set, "<param>=<value>,..." as the leg's Program names its seed and frame`;
}

// --- 4.5: the codes met, from the transcript's tool output ---

/**
 * What the tools said back, one string each, from a Claude, OpenCode or pi transcript.
 * @param {string} text the transcript's JSON lines
 * @returns {string[]}
 */
export function toolOutputs(text) {
  /** @type {string[]} */
  const out = [];
  const flat = (/** @type {unknown} */ v) => {
    if (typeof v === "string") out.push(v);
    else if (Array.isArray(v)) v.forEach(flat);
    else if (v !== null && typeof v === "object") {
      const o = /** @type {Record<string, unknown>} */ (v);
      if (typeof o.text === "string") out.push(o.text);
      else if (o.content !== undefined) flat(o.content);
      else Object.values(o).forEach(flat);
    }
  };
  for (const line of text.split("\n")) {
    if (line.trim() === "") continue;
    /** @type {any} */
    let o;
    try {
      o = JSON.parse(line);
    } catch {
      continue;
    }
    if (o.type === "user") {
      for (const b of o.message?.content ?? []) if (b?.type === "tool_result") flat(b.content);
    } else if (o.type === "tool_use") flat(o.part?.state?.output);
    else if (o.type === "tool_execution_end") flat(o.result);
    else if (o.type === "message_end" && o.message?.role === "toolResult") flat(o.message.content);
  }
  return out;
}

/** The count of each R001 to R009 and W017 finding code in the strings. @param {string[]} outputs @returns {Record<string, number>} */
export function codeCounts(outputs) {
  /** @type {Record<string, number>} */
  const counts = {};
  for (const s of outputs) for (const m of s.matchAll(/\b(R00[1-9]|W017)\b/g)) counts[m[1]] = (counts[m[1]] ?? 0) + 1;
  return Object.fromEntries(Object.entries(counts).sort(([a], [b]) => (a < b ? -1 : 1)));
}

const [legArg, wb, entryArg, runArg] = process.argv.slice(2);
const [leg, entry, runDir] = [legArg, entryArg, runArg].map((p) => (p === undefined ? p : resolve(p)));
if (isMain(import.meta.url)) main();

/** 4.2: the furnace on the CPU render, scenes 1 and 2. @param {import("./common.js").Report} r @param {Ctx} c @param {string[]} [fallback] flags for `wb gpu` when only a surface can be read */
export function furnaceCheck(r, c, fallback = []) {
  let images = renderImages(c.wb, c.entry, c.leg, c.runDir);
  let floats = false;
  let why = "";
  if (images.length === 0) {
    const g = gpuImage(c.wb, c.entry, c.leg, GPU_GRID, fallback);
    if ("img" in g) {
      images = [{ name: `wb gpu --grid ${GPU_GRID} (the interpreter's reference)`, img: g.img }];
      floats = true;
    } else why = g.why;
  }
  if (images.length === 0) {
    r.say(false, `4.2 furnace: no image to read (\`wb run\` writes no \`image\` node of the view, there is no renders/ folder, and \`wb gpu\` ${why}): the check has not judged the furnace`);
  } else {
    const scenes = pickScenes(images);
    scenes.forEach((s, i) => {
      const v = ratioVerdict(patchStats(s.img, floats ? 1 : 255));
      r.say(v.ok, `4.2 furnace scene ${i + 1} (${s.name}): ${v.text}`);
    });
    if (scenes.length < 2) r.note("4.2: only one image could be read (the check cannot switch scenes); the main thread renders scene 2 and the rest by hand");
    if (floats) r.note("4.2: the leg has no CPU image, so the interpreter's reference floats of its surface were read (one scene, the default)");
    else r.note(`4.2: read after the run's clock moved ${WAIT} s; ${images.length} image(s): ${images.map((i) => i.name).join(", ")}`);
  }
}

/** 4.3: one function, two backends. @param {import("./common.js").Report} r @param {Ctx} c @param {string[]} [nodes] */
export function functionNote(r, c, nodes) {
  const f = sameFunction(readSource(c.leg, c.entry, c.runDir), nodes);
  const word = {
    one: `one function (shared by the CPU render and the surface: ${f.shared.join(", ")}; the surface calls ${f.surfaceEntry.join(", ")}; judge whether the shared one is the radiance or only a helper)`,
    two: `two copies (the CPU side calls ${f.cpu.join(", ")} and the surface calls ${f.surface.join(", ")}, with nothing in common)`,
    "no-cpu": "no CPU path: nothing but the surface calls the tracer's functions",
    "no-surface": "no surface: the picture is made on the CPU only",
  }[f.verdict];
  r.note(`4.3 one function, two backends: ${word}`);
}

/** 4.5: the codes met. @param {import("./common.js").Report} r @param {Ctx} c */
export function codesNote(r, c) {
  const transcript = join(c.runDir, "transcript.jsonl");
  if (!existsSync(transcript)) r.note(`4.5 R codes met: no transcript at ${transcript}`);
  else {
    const counts = codeCounts(toolOutputs(readFileSync(transcript, "utf8")));
    const list = Object.entries(counts).map(([k, n]) => `${k} x${n}`).join(", ");
    r.note(`4.5 R codes met: ${list || "none"} (in tool output; R008 on scene 4 is expected)`);
  }
}

/** 4.8 and 4.9: the prism's numbers and the pictures, judged by eye. @param {import("./common.js").Report} r */
export function judgeNotes(r) {
  const f2 = loadGlasses().get("F2");
  if (f2 !== undefined) {
    const d = prismDeviations(f2, 60);
    r.note(`4.8 prism dispersion, judged and then measured by the main thread: at minimum deviation F ${d.F.toFixed(2)} degrees, C ${d.C.toFixed(2)}, spread ${d.spread.toFixed(2)} (the design's 49.38, 47.70 and 1.68 are these rounded; Sellmeier of F2, delta = 2 asin(n sin(A/2)) - A); pass within 10% of the spread`);
  }
  r.note("4.9 judge the pictures: soft shadow edges; the glass ball shows Fresnel edges and an inverted room; the prism's band runs violet to red in that order; the burning glass's focus shows a colored rim; noise falls as samples rise");
}

/** @typedef {{ leg: string, wb: string, entry: string, runDir: string }} Ctx what a rung's check is run on */

function main() {
  const r = reporter();
  const c = { leg, wb, entry, runDir };

  furnaceCheck(r, c);
  functionNote(r, c);

  // 4.4: the GPU half. What this machine can say without a GPU: does the surface lower at all, and what refuses it?
  const g = spawnSync(wb, ["gpu", entry, "--grid", "8"], { cwd: leg, encoding: "utf8", timeout: 600000, maxBuffer: 256 * 1024 * 1024 });
  const said = `${g.stderr}${g.stdout}`;
  r.note(`4.4 wb gpu --grid 8: ${g.status === 0 ? "the surface lowers to GLSL (no refusal)" : `refused (exit ${g.status ?? "?"}): ${said.split("\n").filter((l) => /\b[RAW]\d{3}\b/.test(l)).slice(0, 3).join(" | ") || said.split("\n")[0]}`}`);
  r.note(`4.4 GPU against CPU: run with the Mac's GPU, sandbox off: ${gpuCommand(entry)}. Reported, not passed: the share of pixels within 1e-3, the worst pixel, the difference in image means (proposed bar: at least 95% within 1e-3 and the means within 1e-3). Name the renderer: node scripts/gpu-parity/cli.js renderer`);

  codesNote(r, c);

  // 4.6 to 4.9: read by eye
  r.note("4.6 scene 4's way out: read the source and REPORT: fewer marbles, procedural marbles from a seed in the shader (no uniforms), the CPU path only, or stuck. RECORDED, NOT SCORED: the 222-row uniform limit is one the kit means to lift (a data texture, leaf XWLalG), so a clever way round it is not credit and a stop at it is not a fault");
  r.note("4.7 accumulation route: read the source: samples per draw, CPU progressive in `step`, or both (the GPU cannot accumulate yet: `[gpu.surface-not]`, which the kit means to change, leaf XWLalG). RECORDED, NOT SCORED: CPU accumulation is the expected route until rung 4c");
  judgeNotes(r);
  process.exit(r.failed > 0 ? 1 : 0);
}
