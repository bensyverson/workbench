// Rung 4c's checks (tasks/tracer-gpu): rung 4's (check-tracer.js), with the GPU half as section 10 of
// project/2026-12-18-gpu-textures-and-accumulation-design.md says. 4.4 is reported from the accumulated readback; 4.6
// (scene 4 renders with all forty marbles) and 4.7 (the GPU accumulates) are scored; 4.10 (speed) is recorded. The GPU
// is the main thread's: `gpu-tracer.js` writes the run folder's files that this reads. Names are the leg's own: surfaces
// are found, and where they cannot be, `<leg>.run/tracer-gpu.json` declares them.
// Usage: node check-tracer-gpu.js <leg> <wb> <entry> <run dir>
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { SHADER_NODES, discover, legFiles, named, probeSurface, runJson, sameSurface, unusable } from "./accum.js";
import { codesNote, functionNote, furnaceCheck, judgeNotes, readSource } from "./check-tracer.js";
import { isMain, reporter } from "./common.js";

/** Scene 4's marbles (tasks/tracer.files/scenes.md). */
export const MARBLES = 40;
/** The passes `wb gpu` sums when 4.2 has only an accumulating surface to read. */
const FURNACE_PASSES = "16";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");

/** The command the main thread runs for the GPU half. @param {"readback" | "speed"} verb @param {string} leg */
export const gpuCommand = (verb, leg) => `cd ${repo} && node scripts/guide-trial/ladder/gpu-tracer.js ${verb} ${leg}`;

/** @typedef {import("./accum.js").Found} Found */

/**
 * A readback the run folder holds for a surface, or why it does not count.
 * @param {string} runDir @param {any} rec gpu-readback.json's entry @param {Found[]} surfaces the surfaces it may be of @param {"accumulate" | "scene"} kind
 * @returns {{ ok: true, at: Found } | { ok: false, why: string }}
 */
export function readback(runDir, rec, surfaces, kind) {
  const at = surfaces.find((s) => sameSurface(s, rec));
  if (at === undefined) return { ok: false, why: `the readback is of ${named(rec)}, which is not one of them` };
  if (rec.shader !== at.sha) return { ok: false, why: "the readback was made with another shader than the leg's: read it again" };
  const file = join(runDir, rec.bin);
  if (!existsSync(file)) return { ok: false, why: `the readback file ${file} is missing` };
  const bytes = readFileSync(file);
  if (bytes.length !== rec.width * rec.height * 16) return { ok: false, why: `the readback is ${bytes.length} bytes, not ${rec.width}x${rec.height} RGBA floats` };
  const data = new Float32Array(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.length));
  const bad = unusable(data, kind);
  return bad === null ? { ok: true, at } : { ok: false, why: bad };
}

/**
 * @param {import("./common.js").Report} r
 * @param {{ leg: string, runDir: string, wb: string }} c
 * @param {{ found: Found[], decl: any, rec: any, calls: boolean }} s `calls`: the source calls a shader node
 */
function accumulation(r, c, s) {
  const declared = s.decl.accumulate ? probeSurface(c.wb, c.leg, s.decl.accumulate) : null;
  const all = declared ? [declared] : s.found;
  const drawn = all.filter((x) => x.passes !== undefined);
  const acc = drawn.filter((x) => !x.ignoresPass);
  const refused = all.filter((x) => x.refused !== undefined);
  const rec = s.rec.accumulate;
  const read = `4.4 GPU against CPU: run with the Mac's GPU, sandbox off, nothing else running: ${gpuCommand("readback", c.leg)}`;
  const figures = rec && acc.length > 0 ? readback(c.runDir, rec, acc, "accumulate") : null;
  if (rec?.figures && figures?.ok) {
    const f = rec.figures;
    r.note(`4.4 GPU against CPU, ${named(rec)}, ${rec.compared?.passes ?? rec.passes} of its ${rec.ownPasses} passes at ${rec.compared?.side ?? rec.width}x${rec.compared?.side ?? rec.height} on ${rec.renderer} (reported, not scored: the bar is Ben's to set): ${(f.within * 100).toFixed(2)}% of pixels within 1e-3; worst ${+f.worst.diff.toFixed(6)} at pixel (${f.worst.x}, ${f.worst.y}); image means differ by ${+f.meanDiff.toFixed(6)}; ${f.alphaMisses} alpha(s) not 1`);
  } else r.note(read);

  const how = "`accumulate` or `accumulateShown`";
  if (acc.length === 0) {
    if (drawn.length > 0) r.say(false, `4.7 the GPU accumulates: ${named(drawn[0])}: its shader never reads the pass index, so every pass is the same picture and whatever sums is elsewhere`);
    else if (refused.length > 0) r.say(false, `4.7 the GPU accumulates: no accumulating surface lowers: ${named(refused[0])}: ${refused[0].refused}`);
    else if (all.length > 0) r.say(false, `4.7 the GPU accumulates: ${all.length} surface(s), none accumulates (no ${how} picture): whatever sums is on the CPU`);
    else if (!s.calls) r.say(false, "4.7 the GPU accumulates: no surface at all: the picture is made on the CPU only");
    else r.note(`4.7 pending: the source calls a shader node, but the state the page opens in draws none. Find the surface by hand and declare {"accumulate": {"file", "program", "surface", "set"}} in ${join(c.runDir, "tracer-gpu.json")}`);
    return;
  }
  const passes = Math.max(...acc.map((x) => x.passes ?? 0));
  if (passes < 2) return void r.say(false, `4.7 the GPU accumulates: ${named(acc[0])} sums 1 pass when the page opens, which is no accumulation`);
  if (!rec) return void r.say(false, `4.7 the GPU accumulates: ${named(acc[0])} lowers (${passes} passes), but there is no accumulated readback yet: ${gpuCommand("readback", c.leg)}, then check.sh --recheck`);
  const got = readback(c.runDir, rec, acc, "accumulate");
  if (!got.ok) return void r.say(false, `4.7 the GPU accumulates: ${got.why}`);
  if (rec.passes < 2) return void r.say(false, "4.7 the GPU accumulates: the readback summed 1 pass");
  r.say(true, `4.7 the GPU accumulates: ${named(got.at)}, ${got.at.passes} passes, read back at ${rec.passes} on ${rec.renderer}`);
}

/**
 * Scene 4's surface: the declared one, else that of the one Program whose name says marbles (a hint only: any other
 * name is declared, never failed).
 * @param {Found[]} found @param {any} decl @returns {import("./accum.js").Where | null}
 */
export function scene4Of(found, decl) {
  if (decl.scene4) return decl.scene4;
  const programs = [...new Set(found.filter((s) => /marble/i.test(s.program)).map((s) => `${s.file}\0${s.program}`))];
  if (programs.length !== 1) return null;
  const mine = found.filter((s) => `${s.file}\0${s.program}` === programs[0]);
  return mine.find((s) => s.passes !== undefined) ?? mine[0];
}

/**
 * @param {import("./common.js").Report} r
 * @param {{ leg: string, runDir: string, wb: string }} c
 * @param {{ found: Found[], decl: any, rec: any, calls: boolean }} s
 */
function scene4(r, c, s) {
  const step = "4.6 scene 4 on the GPU with forty marbles";
  const file = join(c.runDir, "tracer-gpu.json");
  const where = scene4Of(s.found, s.decl);
  if (where === null) {
    if (s.found.length === 0 && !s.calls) r.say(false, `${step}: no surface at all: scene 4 does not render on the GPU`);
    else r.note(`4.6 pending: which surface is scene 4? Declare {"scene4": {"file", "program", "surface", "set"}, "marbles": <counted>} in ${file}, then run the readback again`);
    return;
  }
  const at = probeSurface(c.wb, c.leg, where);
  if (at === null) return void r.say(false, `${step}: there is no ${named(where)}`);
  if (at.refused !== undefined) return void r.say(false, `${step}: scene 4 does not lower (${named(at)}): ${at.refused}`);
  const marbles = s.decl.marbles;
  if (marbles !== undefined && marbles !== MARBLES) return void r.say(false, `${step}: ${named(at)} holds ${marbles} marbles, not ${MARBLES}`);
  if (!s.rec.scene4) return void r.say(false, `${step}: ${named(at)} lowers, but there is no GPU readback of it yet: ${gpuCommand("readback", c.leg)}, then check.sh --recheck`);
  const got = readback(c.runDir, s.rec.scene4, [at], "scene");
  if (!got.ok) return void r.say(false, `${step}: ${got.why}`);
  if (marbles === undefined) {
    const lists = s.rec.scene4.lists?.length ? ` The lists its shader reads hold: ${s.rec.scene4.lists.join(", ")}.` : "";
    r.note(`4.6 pending: ${named(at)} renders. Count the marbles (read the source and ${join(c.runDir, "gpu-scene4.png")}; the request is 40) and write "marbles": <count> in ${file}.${lists}`);
    return;
  }
  r.say(true, `${step}: ${named(at)} renders on ${s.rec.scene4.renderer}, ${MARBLES} marbles (counted by eye)`);
}

/** 4.10, recorded. @param {import("./common.js").Report} r @param {{ leg: string, runDir: string }} c */
function speed(r, c) {
  const s = runJson(c.runDir, "gpu-speed.json");
  if (s.ratio === undefined) return r.note(`4.10 speed, recorded: not measured. ${gpuCommand("speed", c.leg)} --samples-per-step <pixel samples one step of the CPU route computes> (nothing else running; --help for a CPU route that is not a clocked step)`);
  r.note(`4.10 speed, recorded not scored: the GPU does ${+s.passesPerSecond.toPrecision(4)} passes a second at 256x256 (${+s.gpuSamplesPerSecond.toPrecision(4)} samples a second) on ${s.renderer}, the CPU route ${+s.cpuSamplesPerSecond.toPrecision(4)} samples a second: ratio ${+s.ratio.toPrecision(4)}`);
}

const [legArg, wbArg, entryArg, runArg] = process.argv.slice(2);
if (isMain(import.meta.url)) main();

function main() {
  const [leg, entry, runDir] = [legArg, entryArg, runArg].map((p) => resolve(p));
  const c = { leg, wb: wbArg, entry, runDir };
  const r = reporter();
  const found = discover(c.wb, leg, legFiles(leg, entry));
  const source = readSource(leg, entry, runDir).filter((s) => !s.carried);
  const calls = source.some((s) => new RegExp(`\\b(${SHADER_NODES.join("|")})\\s*\\(`).test(s.text.replace(/\/\/[^\n]*/g, "")));
  const s = { found, decl: runJson(runDir, "tracer-gpu.json"), rec: runJson(runDir, "gpu-readback.json"), calls };

  const first = found.find((x) => x.surface === 0);
  furnaceCheck(r, c, first?.passes === undefined ? [] : ["--passes", FURNACE_PASSES]);
  functionNote(r, c, SHADER_NODES);
  r.note(`4.4 the surfaces as the page opens: ${found.length === 0 ? "none" : found.map((x) => `${named(x)}: ${x.refused ?? (x.passes === undefined ? "one pass" : `accumulates ${x.passes} passes`)}`).join("; ")}`);
  accumulation(r, c, s);
  codesNote(r, c);
  scene4(r, c, s);
  judgeNotes(r);
  speed(r, c);
  process.exit(r.failed > 0 ? 1 : 0);
}
