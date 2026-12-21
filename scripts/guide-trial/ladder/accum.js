// Rung 4c's reading of a leg's GPU surfaces: which there are (whatever the leg named them), which accumulate, and what a
// GPU readback of one says. No GPU here: `wb gpu` lowers and the pictures are read from a file.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { crc32, deflateSync } from "node:zlib";
import { docsOf } from "../recover.js";
import { programsOf } from "./common.js";

/** A pixel counts as equal when every color component is within this. */
export const WITHIN = 1e-3;
/** The most surfaces of one Program the discovery looks at. */
const MOST_SURFACES = 32;

/** The view functions that draw a shader. */
export const SHADER_NODES = ["surface", "accumulate", "accumulateShown"];

/**
 * The Bench files the leg's page is built from: the non-package documents page.html carries, and `entry`; with neither,
 * the .bench files at the leg's root. Relative to the leg.
 * @param {string} leg @param {string} [entry] @returns {string[]}
 */
export function legFiles(leg, entry) {
  /** @type {Set<string>} */
  const out = new Set();
  const page = join(leg, "page.html");
  if (existsSync(page)) for (const d of docsOf(readFileSync(page, "utf8"))) if (d.package === undefined && d.name.endsWith(".bench") && existsSync(join(leg, d.name))) out.add(d.name);
  if (entry !== undefined && existsSync(resolve(leg, entry))) out.add(relative(leg, resolve(leg, entry)));
  if (out.size === 0) for (const n of readdirSync(leg).sort()) if (n.endsWith(".bench")) out.add(n);
  return [...out];
}

/** What names a surface: the file, the Program, its number and the params set. @typedef {{ file: string, program: string, surface: number, set?: string }} Where */

/** A surface as `wb gpu` says it: `passes` when it accumulates, `sha` of its shader, `refused` with the reason when it does not lower. @typedef {Where & { passes?: number, sha?: string, ignoresPass?: boolean, refused?: string }} Found */

/**
 * The fingerprint of a surface's shader: the GLSL of the pass (or pixel) program and of the show program.
 * @param {{ glsl: string, accumulate?: { show: { glsl: string } } }} j
 */
export const shaderSha = (j) => createHash("sha256").update(`${j.glsl}\0${j.accumulate?.show.glsl ?? ""}`).digest("hex");

/**
 * True when the pass program's shader never reads its pass index: every pass is then the same picture, so the mean is one
 * pass, whatever was summed before it (on the CPU, say). False for a text this cannot read.
 * @param {string} glsl the pass program
 */
export function ignoresPass(glsl) {
  const call = /texelFetch\(wb_acc[^\n]*\+ (?:vec4\()?(\w+)\(wb_uv, wb_pass\)/.exec(glsl);
  if (!call) return false;
  const def = new RegExp(`^\\S+ ${call[1]}\\(vec2 \\w+, int (\\w+)\\) \\{\\n([\\s\\S]*?)\\n\\}`, "m").exec(glsl);
  return def !== null && !new RegExp(`\\b${def[1]}\\b`).test(def[2]);
}

/**
 * `wb gpu` for one surface, in the leg.
 * @param {string} wb @param {string} leg @param {Where} w @param {string[]} more
 */
export function wbGpu(wb, leg, w, more) {
  const args = ["gpu", resolve(leg, w.file), "--surface", String(w.surface), ...more];
  if (w.program !== "") args.push("--program", w.program);
  if (w.set) args.push("--set", w.set);
  return spawnSync(wb, args, { cwd: leg, encoding: "utf8", timeout: 600000, maxBuffer: 1 << 30 });
}

/**
 * One surface, lowered at one pixel. `null` when the Program has no surface of that number.
 * @param {string} wb @param {string} leg @param {Where} w @returns {Found | null}
 */
export function probeSurface(wb, leg, w) {
  const r = wbGpu(wb, leg, w, ["--grid", "1", "--json"]);
  if (r.status === 2 && /is not one/.test(r.stderr)) return null;
  if (r.status === 0) {
    const j = JSON.parse(r.stdout);
    return { ...w, program: w.program || (j.program ?? ""), passes: j.accumulate?.passes, sha: shaderSha(j), ...(j.accumulate ? { ignoresPass: ignoresPass(j.glsl) } : {}) };
  }
  const said = `${r.stderr}${r.stdout}`.trim();
  return { ...w, refused: said.split("\n").find((l) => /\b[RAW]\d{3}\b/.test(l)) ?? said.split("\n")[0] ?? `wb gpu exit ${r.status}` };
}

/**
 * Every surface of every Program in the files, in the state the page opens in.
 * @param {string} wb @param {string} leg @param {string[]} files @returns {Found[]}
 */
export function discover(wb, leg, files) {
  /** @type {Found[]} */
  const out = [];
  for (const file of files) {
    const programs = programsOf(wb, resolve(leg, file), leg);
    for (const program of programs.length > 0 ? programs : [""]) {
      for (let surface = 0; surface < MOST_SURFACES; surface++) {
        const s = probeSurface(wb, leg, { file, program, surface });
        if (s === null) break;
        out.push(s);
        // a refused shader has neighbors; anything else (the view trapped, the file does not check) would repeat
        if (s.refused !== undefined && !/did not take surface|W020/.test(s.refused)) break;
      }
    }
  }
  return out;
}

/** True when two names are the same surface. @param {Where} a @param {Where} b */
export const sameSurface = (a, b) => a.file === b.file && a.program === b.program && a.surface === b.surface && (a.set ?? "") === (b.set ?? "");

/** `main.bench, Program marbles, surface 0`. @param {Where} w */
export const named = (w) => `${w.file}${w.program ? `, Program ${w.program}` : ""}, surface ${w.surface}${w.set ? `, --set ${w.set}` : ""}`;

/**
 * The GPU's picture against the interpreter's (both RGBA floats, rows from the bottom): the share of pixels whose color is
 * within 1e-3, the worst component, the largest difference of the images' mean color, and the alphas that are not 1.
 * @param {ArrayLike<number>} gpu @param {ArrayLike<number>} reference @param {number} width
 */
export function figures(gpu, reference, width) {
  const n = reference.length / 4;
  let inside = 0;
  let alphaMisses = 0;
  let worst = { diff: 0, x: 0, y: 0 };
  const sums = [0, 0, 0];
  for (let p = 0; p < n; p++) {
    let most = 0;
    for (let k = 0; k < 3; k++) {
      const d = Math.abs(gpu[p * 4 + k] - reference[p * 4 + k]);
      most = Number.isNaN(d) ? Infinity : Math.max(most, d);
      sums[k] += gpu[p * 4 + k] - reference[p * 4 + k];
    }
    if (most <= WITHIN) inside++;
    if (gpu[p * 4 + 3] !== 1) alphaMisses++;
    if (most > worst.diff) worst = { diff: most, x: p % width, y: Math.floor(p / width) };
  }
  return { within: inside / n, worst, meanDiff: Math.max(...sums.map((s) => Math.abs(s) / n)), alphaMisses };
}

/**
 * Why a readback is no render, or null. `accumulate` allows one flat color short of white and black (a furnace is flat);
 * `scene` (forty marbles) does not.
 * @param {ArrayLike<number>} data RGBA floats @param {"accumulate" | "scene"} kind @returns {string | null}
 */
export function unusable(data, kind) {
  let lo = Infinity;
  let hi = -Infinity;
  const first = [data[0], data[1], data[2]];
  let spread = 0;
  for (let i = 0; i < data.length; i += 4) {
    for (let k = 0; k < 3; k++) {
      const v = data[i + k];
      if (!Number.isFinite(v)) return "a color is not finite";
      lo = Math.min(lo, v);
      hi = Math.max(hi, v);
      spread = Math.max(spread, Math.abs(v - first[k]));
    }
  }
  if (lo >= 0.995) return "every pixel is white";
  if (hi <= 0.004) return "every pixel is black";
  if (kind === "scene" && spread < 0.01) return "the picture is flat: forty marbles are not one color";
  return null;
}

/**
 * An 8-bit RGB PNG of GL's float rows (bottom first), so a person can look at a readback.
 * @param {ArrayLike<number>} data RGBA @param {number} width @param {number} height
 */
export function pngOf(data, width, height) {
  const raw = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      for (let k = 0; k < 3; k++) {
        const v = data[((height - 1 - y) * width + x) * 4 + k];
        raw[y * (width * 3 + 1) + 1 + x * 3 + k] = Math.round(255 * Math.min(1, Math.max(0, Number.isNaN(v) ? 0 : v)));
      }
    }
  }
  const chunk = (/** @type {string} */ type, /** @type {Buffer} */ body) => {
    const head = Buffer.alloc(4);
    head.writeUInt32BE(body.length);
    const typed = Buffer.concat([Buffer.from(type), body]);
    const tail = Buffer.alloc(4);
    tail.writeUInt32BE(crc32(typed));
    return Buffer.concat([head, typed, tail]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 2;
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}

/** A JSON file of the run folder, or `{}`. @param {string} runDir @param {string} name @returns {any} */
export function runJson(runDir, name) {
  try {
    return JSON.parse(readFileSync(join(runDir, name), "utf8"));
  } catch (e) {
    if (/** @type {NodeJS.ErrnoException} */ (e).code === "ENOENT") return {};
    throw new Error(`${join(runDir, name)} is not JSON: ${/** @type {Error} */ (e).message}`);
  }
}
