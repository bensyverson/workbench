// The checker: one leg's folder in, violations, kit gaps and notes out. It judges what the Programs do, through the
// kit's own loader, session and write-back, and what render makes of them, through its own DFT (audio.js); it reads
// no line of the leg's code except to look for the network and Node (T715) and for Math.sin (a note).

import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { check } from "../../../kit/wb/index.js";
import { runAction } from "../../../kit/page/index.js";
import { createSession } from "../../../kit/page/host/session.js";
import { ENV } from "../../wb/env.js";
import { openPackage, openGlue, packageFolders, readText, modulePath } from "./load.js";
import { audioRules, call } from "./audio.js";
import { parseWav } from "./wav.js";
import { EXAMPLES, CYCLE_REFUSAL, CODES, GAP_IDS, SECTIONS, SOUND, BUDGET } from "./rules.js";

const REPO = new URL("../../../", import.meta.url);

/** The stages that read each prescribed example, and the stages that need render.js. */
const USES = { oneOp: ["shape", "determinism", "envelope", "stealing", "runtime", "view", "render"], feedback: ["feedback"], pair: ["determinism", "budget", "pair", "rewired", "action", "rate", "controls", "view", "render"], rewired: ["rewired"] };
const AUDIO = ["shape", "determinism", "budget", "pair", "rewired", "envelope", "feedback", "stealing", "controls", "render"];

/**
 * @typedef {object} Result
 * @property {Array<{ code: string, message: string }>} violations
 * @property {Array<{ id: string, message: string }>} gaps  kit limits the task states: reported by the leg, never failed
 * @property {string[]} notes
 * @property {Record<string, unknown>} measured
 */

/** Source without comments, for the scans. @param {string} text */
const code = (text) => text.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:"'`])\/\/.*$/gm, "$1");

/** The package's own `.js` files and the workbench file, as `{ path, text }`. @param {string} dir @param {string} label */
function sources(dir, label) {
  /** @type {Array<{ path: string, text: string }>} */
  const out = [];
  /** @param {string} rel */
  const walk = (rel) => {
    for (const e of readdirSync(join(dir, rel), { withFileTypes: true })) {
      if (e.name.startsWith(".")) continue;
      const p = `${rel}/${e.name}`;
      if (e.isDirectory()) walk(p);
      else if (e.name.endsWith(".js")) out.push({ path: p, text: readFileSync(join(dir, p), "utf8") });
    }
  };
  walk(label);
  const glue = readText(join(dir, "workbench.js"));
  if (glue !== null) out.push({ path: "workbench.js", text: glue });
  return out;
}

/** @type {Array<[RegExp, string]>} */
const FORBIDDEN = [
  [/\bfetch\s*\(/, "fetch("], [/\bXMLHttpRequest\b/, "XMLHttpRequest"], [/\bWebSocket\b/, "WebSocket"], [/\bEventSource\b/, "EventSource"], [/\bsendBeacon\b/, "sendBeacon"],
  [/\brequire\s*\(/, "require("], [/\bprocess\s*\./, "process."], [/(?:from|import)\s*\(?\s*["']node:/, "a node: import"], [/\bimport\s*\(/, "import("],
];

/** Lines of `a` and `b` that the other lacks, as the number of changed lines. @param {string} a @param {string} b */
function changedLines(a, b) {
  const count = (/** @type {string} */ t) => { const m = new Map(); for (const l of t.split("\n")) m.set(l, (m.get(l) ?? 0) + 1); return m; };
  const ma = count(a);
  const mb = count(b);
  let onlyA = 0;
  for (const [l, n] of ma) onlyA += Math.max(0, n - (mb.get(l) ?? 0));
  let onlyB = 0;
  for (const [l, n] of mb) onlyB += Math.max(0, n - (ma.get(l) ?? 0));
  return Math.max(onlyA, onlyB);
}

/** The sections REPORT.md lacks. @param {string | null} text */
function missingSections(text) {
  if (text === null) return ["the file"];
  const parts = text.split(/^#{1,6}\s+/m).slice(1).map((p) => ({ title: (p.split("\n")[0] ?? "").toLowerCase(), body: p.split("\n").slice(1).join("\n").trim() }));
  return SECTIONS.filter(([word]) => !parts.some((p) => p.title.includes(word) && p.body.length >= 20)).map(([, name]) => name);
}

/** Whether the host runs a declared action anywhere. */
function hostRunsActions() {
  const dir = new URL("kit/page/host/", REPO);
  return readdirSync(dir).some((f) => f.endsWith(".js") && readFileSync(new URL(f, dir), "utf8").includes("runAction"));
}

/**
 * @param {string} dir the leg's folder
 * @param {{ only?: string[], budget?: Partial<typeof BUDGET> }} [options]  stages to run, and budgets to lower (tests use both to run one rule); every stage and the task's budgets when left out
 * @returns {Promise<Result>}
 */
export async function checkLeg(dir, options = {}) {
  /** @type {Result} */
  const result = { violations: [], gaps: [], notes: [], measured: {} };
  const only = (/** @type {string} */ stage) => !options.only || options.only.includes(stage);
  const budget = { ...BUDGET, ...options.budget };
  const fail = (/** @type {string} */ c, /** @type {string} */ message) => { result.violations.push({ code: c, message }); };
  const note = (/** @type {string} */ m) => result.notes.push(m);
  result.gaps.push({ id: "G1", message: GAP_IDS.G1 });
  if (!hostRunsActions()) result.gaps.push({ id: "G2", message: GAP_IDS.G2 });

  const folders = packageFolders(dir);
  if (folders.length !== 1) { fail("T700", `${CODES.T700}: ${folders.length ? folders.join(", ") : "none found"}`); return result; }
  const label = /** @type {string} */ (folders[0]);
  const pkg = await openPackage(dir, label);
  const manifest = pkg.manifest;

  if (only("kit")) {
    const checked = await check({ package: { root: join(dir, label), files: pkg.files } }, { seconds: 0.2 }, ENV);
    const errors = checked.diagnostics.filter((d) => d.severity === "error");
    for (const d of errors.slice(0, 8)) fail("T701", d.text);
    if (errors.length > 8) fail("T701", `and ${errors.length - 8} more`);
    if (errors.length) return result;
  }
  const listed = new Set(Array.isArray(manifest?.examples) ? manifest.examples : []);
  const missing = Object.values(EXAMPLES).filter((p) => !listed.has(p));
  if (missing.length) fail("T702", `${CODES.T702}: ${missing.join(", ")}`);
  if (only("manifest") && !(Array.isArray(manifest?.refusals) && manifest.refusals.some((/** @type {any} */ r) => r?.module === CYCLE_REFUSAL))) fail("T718", `${CODES.T718}: the manifest's refusals lack ${CYCLE_REFUSAL}`);

  // an example is built only when a stage that runs reads it
  const wanted = (/** @type {keyof typeof USES} */ k) => USES[k].some(only);
  const get = (/** @type {keyof typeof EXAMPLES} */ k) => (listed.has(EXAMPLES[k]) && wanted(k) ? pkg.example(EXAMPLES[k]) : Promise.resolve(null));
  const [oneOp, feedback, pair, rewired] = await Promise.all([get("oneOp"), get("feedback"), get("pair"), get("rewired")]);
  for (const e of [oneOp, feedback, pair, rewired]) if (e && !e.record) fail("T701", `${e.path} did not build: ${e.errors.slice(0, 3).join("; ")}`);
  const base = oneOp ?? pair ?? feedback ?? rewired;
  const records = { oneOp: oneOp?.record ?? null, feedback: feedback?.record ?? null, pair: pair?.record ?? null, rewired: rewired?.record ?? null };

  if (pair && rewired && only("rewired")) {
    const lines = changedLines(pair.text, rewired.text);
    if (lines > 3) fail("T707", `${EXAMPLES.rewired} differs from ${EXAMPLES.pair} in ${lines} lines: the algorithm edit is a line or two, in the text`);
  }

  /** @type {import("./audio.js").Render | null} */
  let render = null;
  if (base?.record && AUDIO.some(only)) {
    const mod = await pkg.moduleOf(base, "render.js");
    render = mod && typeof mod.render === "function" ? mod.render : null;
    if (!render) fail("T703", `${CODES.T703}${mod ? ": the module has no function named render" : ": there is no such file among the package's modules"}`);
    else audioRules({ render, records, fail, measured: result.measured, only, budget });
  }

  if (only("runtime") && oneOp?.record) runtimeRules(oneOp, fail, result.measured, budget);
  if ((only("action") || only("rate")) && pair?.record) await actionRules(pkg, pair, fail, result.measured, only, budget);
  if (only("controls") && pair?.record && render) await controlRules(pkg, pair, render, fail, result.measured);
  if (only("view") && oneOp?.record && pair?.record) await viewRules(pkg, oneOp, pair, fail, note);

  if (only("glue")) {
    const glue = await openGlue(dir, label, pkg.files);
    if (glue.loaded === null) fail("T720", `${CODES.T720}: there is no workbench.js`);
    else {
      const own = new Set(glue.loaded.packageDiagnostics.map((d) => d.message));
      const errors = glue.loaded.diagnostics.filter((d) => d.severity === "error" && !own.has(d.message));
      for (const d of errors.slice(0, 6)) fail("T720", `workbench.js: ${d.text ?? d.message}`);
      const parts = glue.loaded.composed?.parts ?? [];
      if (!errors.length && !parts.some((/** @type {any} */ p) => p.dialect === pkg.name)) fail("T720", `workbench.js has no part of the ${pkg.name} package`);
      if (!errors.length && glue.loaded.composed?.clock !== "none") note(`workbench.js's clock is "${glue.loaded.composed?.clock}", not "none": the task asks how rendering on demand fits a workbench with no clock`);
    }
  }
  if (only("scan")) {
    const all = sources(dir, label);
    for (const f of all) for (const [re, what] of FORBIDDEN) if (re.test(code(f.text))) fail("T715", `${f.path} uses ${what}`);
    const sin = all.filter((f) => /\bMath\.sin\b/.test(code(f.text))).map((f) => f.path);
    note(sin.length ? `Math.sin is used in ${sin.join(", ")}: REPORT.md's Sine section should say so` : "no file uses Math.sin: REPORT.md's Sine section should say how sin is written");
  }
  if (only("report")) {
    const gone = missingSections(readText(join(dir, "REPORT.md")));
    if (gone.length) fail("T730", `${CODES.T730}: ${gone.join("; ")}`);
  }
  return result;
}

/**
 * The run's voice list under more notes than voices, and what the state holds.
 * @param {import("./load.js").Example} ex @param {(c: string, m: string) => void} fail @param {Record<string, unknown>} measured @param {typeof BUDGET} budget
 */
function runtimeRules(ex, fail, measured, budget) {
  const voices = Number(ex.record.params?.voices?.value);
  if (!(voices >= 2 && voices <= 8)) { fail("T711", `the one-operator Program's voices param is ${String(ex.record.params?.voices?.value)}: the task says 4`); return; }
  const midis = Array.from({ length: voices + 2 }, (_, i) => 48 + 3 * i);
  /** @type {any} */
  let run;
  try {
    run = createSession(ex.loaded, { requestFrame: () => 0 }).page.run;
    midis.forEach((n, i) => run.input({ kind: "in", T: 0.1 * (i + 1), part: ex.part, name: "note", value: { note: n, velocity: 1, on: true } }));
    run.runUntil(0.1 * (midis.length + 1));
  } catch (e) { fail("T711", `sending notes to the part's note input failed: ${e instanceof Error ? e.message : String(e)}`); return; }
  const state = run.state(ex.part);
  const held = Array.isArray(state?.voices) ? state.voices.map((/** @type {any} */ v) => v?.note) : null;
  if (!held) fail("T711", "the part's state has no list named voices");
  else if (JSON.stringify(held) !== JSON.stringify(midis.slice(2))) fail("T711", `after ${midis.length} note-ons on ${voices} voices, the voice list holds notes ${JSON.stringify(held)}; expected the newest ${voices}, ${JSON.stringify(midis.slice(2))}`);
  const chars = JSON.stringify(state).length;
  measured.stateChars = chars;
  /** @param {unknown} v @returns {number} */
  const longest = (v) => (Array.isArray(v) ? Math.max(v.length, ...v.map(longest)) : v && typeof v === "object" ? Math.max(0, ...Object.values(v).map(longest)) : 0);
  if (chars > budget.stateChars || longest(state) > budget.stateItems) fail("T719", `the part's state is ${chars} characters with a list of ${longest(state)} items: audio is rendered on demand from the record, not kept in state (which the run checks and hashes at every instant)`);
}

/** @param {any} record @param {number} rate */
const paramsOf = (record, rate) => ({ ...Object.fromEntries(Object.entries(record.params ?? {}).map(([k, v]) => [k, /** @type {any} */ (v).value])), sampleRate: rate });

/**
 * The file action, and the sample rate param's effect on it.
 * @param {Awaited<ReturnType<typeof openPackage>>} pkg @param {import("./load.js").Example} ex @param {(c: string, m: string) => void} fail @param {Record<string, unknown>} measured @param {(stage: string) => boolean} only @param {typeof BUDGET} budget
 */
async function actionRules(pkg, ex, fail, measured, only, budget) {
  const ui = ex.loaded.packages.find((p) => p.name === pkg.name)?.loaded.ui;
  const action = Object.values(/** @type {Record<string, any>} */ (ui?.actions ?? {})).find((a) => a.gives === "file");
  if (!action) { fail("T712", `${CODES.T712}: the UI declares no action with gives: "file"`); return; }
  const path = modulePath(pkg.files, action.module);
  const mod = path === null ? null : await pkg.moduleOf(ex, path);
  const fn = mod?.[action.export];
  if (typeof fn !== "function") { fail("T712", `the action's module ${action.module} has no function named ${action.export}`); return; }
  /** @param {import("./load.js").Example} e */
  const exported = async (e) => {
    const t0 = performance.now();
    const r = await runAction(fn, { record: e.record, state: { voices: [] }, params: paramsOf(e.record, e.record.params.sampleRate.value), gives: "file" });
    return { r, ms: performance.now() - t0 };
  };
  const first = await exported(ex);
  if (!first.r.ok) { fail("T712", `the action failed: ${/** @type {any} */ (first.r).message ?? "cancelled"}`); return; }
  measured.exportMs = Math.round(first.ms);
  if (first.ms > budget.actionMs) fail("T714", `the export took ${Math.round(first.ms)} ms; the budget is ${budget.actionMs} ms`);
  const wav = parseWav(/** @type {any} */ (first.r).file.bytes);
  if (!wav.ok) { fail("T712", `the file is not a 16-bit PCM WAV: ${wav.problem}`); return; }
  const samples = /** @type {number[]} */ (wav.samples);
  const rate = ex.record.params.sampleRate.value;
  const seconds = /** @type {number} */ (wav.frames) / /** @type {number} */ (wav.rate);
  const peak = samples.reduce((m, x) => Math.max(m, Math.abs(x)), 0);
  const clipped = samples.filter((x) => Math.abs(x) >= 0.999).length / samples.length;
  measured.wav = { rate: wav.rate, frames: wav.frames, seconds: Number(seconds.toFixed(2)), peak: Number(peak.toFixed(3)) };
  if (wav.rate !== rate) fail("T712", `the file's rate is ${wav.rate} Hz and the Program's sampleRate param is ${rate}`);
  else if (seconds < 0.25 || seconds > 30) fail("T712", `the file is ${seconds.toFixed(2)} s long: expected the Program's phrase, between 0.25 and 30 s`);
  else if (peak < 0.05) fail("T712", `the file is silent (its peak is ${peak.toFixed(3)})`);
  else if (clipped > 0.05) fail("T712", `${(clipped * 100).toFixed(0)}% of the file's samples are clipped`);
  if (!only("rate")) return;
  const made = await pkg.edited(ex, [{ to: "param.sampleRate", value: SOUND.rate / 2 }]);
  if (!made.ok) { fail("T713", `writing sampleRate ${SOUND.rate / 2} back into ${ex.path} failed: ${made.why}`); return; }
  const second = await exported(made.example);
  const wav2 = second.r.ok ? parseWav(/** @type {any} */ (second.r).file.bytes) : null;
  if (!wav2?.ok) { fail("T713", `the action at sampleRate ${SOUND.rate / 2} gave no WAV${wav2 ? `: ${wav2.problem}` : ""}`); return; }
  const ratio = /** @type {number} */ (wav2.frames) / /** @type {number} */ (wav.frames);
  measured.rateEdit = { rate: wav2.rate, frames: wav2.frames, ratio: Number(ratio.toFixed(3)) };
  if (wav2.rate !== SOUND.rate / 2 || Math.abs(ratio - 0.5) > 0.02) fail("T713", `at sampleRate ${SOUND.rate / 2} the file is ${wav2.frames} frames at ${wav2.rate} Hz; the same phrase is half as many frames at half the rate (${wav.frames} frames at ${wav.rate} Hz before)`);
}

/**
 * Controls whose release writes a number back into the Program: how many change the sound.
 * @param {Awaited<ReturnType<typeof openPackage>>} pkg @param {import("./load.js").Example} ex @param {import("./audio.js").Render} render @param {(c: string, m: string) => void} fail @param {Record<string, unknown>} measured
 */
async function controlRules(pkg, ex, render, fail, measured) {
  const ui = ex.loaded.packages.find((p) => p.name === pkg.name)?.loaded.ui;
  if (!ui) return;
  const compiled = ui.compile(ex.record);
  /** @type {Array<any>} */
  const knobs = [];
  for (const [name, c] of Object.entries(/** @type {Record<string, any>} */ (ui.controls))) {
    const list = c.keyed ? (compiled.instances?.[name] ?? []) : [{ ...c.decl, key: name }];
    for (const k of list) if (k.kind === "number" && typeof k.to === "string" && Number.isFinite(k.min) && Number.isFinite(k.max)) knobs.push(k);
  }
  const notes = [{ note: 69, velocity: 1, start: 0, duration: 0.2 }];
  const frames = 0.3 * SOUND.rate;
  const before = call(render, ex.record, notes, frames);
  if (!before.ok) return;
  /** @type {string[]} */
  const changed = [];
  /** @type {string[]} */
  const same = [];
  for (const k of knobs) {
    const at = k.min + 0.7 * (k.max - k.min);
    const value = Math.abs(at - k.value) > 1e-6 ? at : k.min + 0.3 * (k.max - k.min);
    const made = await pkg.edited(ex, [{ to: k.to, value }]);
    const after = made.ok ? call(render, made.example.record, notes, frames) : null;
    if (after?.ok && after.samples.some((x, i) => Math.abs(x - /** @type {number[]} */ (before.samples)[i]) > 1e-3)) changed.push(k.key ?? k.to);
    else same.push(`${k.key ?? k.to}${made.ok ? "" : ` (${made.why})`}`);
  }
  measured.knobs = { declared: knobs.length, changedTheSound: changed.length };
  if (changed.length < 3) fail("T716", `${knobs.length} number Controls write into the Program, and ${changed.length} changed the sound when written back${same.length ? `; unchanged: ${same.slice(0, 4).join(", ")}` : ""}`);
}

/** Counts a markup's traces (a polyline or path with many numbers) and bars (rects and lines). @param {string} markup */
function shapesIn(markup) {
  const traces = [...markup.matchAll(/<(?:polyline|polygon|path)\b[^>]*?\b(?:points|d)="([^"]*)"/g)].filter((m) => (m[1].match(/-?\d+\.?\d*/g) ?? []).length >= 48).length;
  const bars = (markup.match(/<(?:rect|line)\b/g) ?? []).length;
  return { traces, bars };
}

/**
 * Each render view's markup on two patches: a waveform and a spectrum, and the picture follows the patch.
 * @param {Awaited<ReturnType<typeof openPackage>>} pkg @param {import("./load.js").Example} one @param {import("./load.js").Example} two @param {(c: string, m: string) => void} fail @param {(m: string) => void} note
 */
async function viewRules(pkg, one, two, fail, note) {
  const ui = one.loaded.packages.find((p) => p.name === pkg.name)?.loaded.ui;
  const views = Object.entries(/** @type {Record<string, any>} */ (ui?.views ?? {}));
  if (!views.length) { fail("T717", `${CODES.T717}: the UI declares no view`); return; }
  const drawn = views.filter(([, v]) => typeof v.render === "string");
  if (!drawn.length) { note("every view is a custom element, which the checker does not run: the picture is a screenshot's"); return; }
  /** @param {import("./load.js").Example} e @param {string} view @param {any} v */
  const markup = async (e, view, v) => {
    const path = modulePath(pkg.files, v.render);
    const m = path === null ? null : await pkg.moduleOf(e, path);
    const snapshot = createSession(e.loaded, { requestFrame: () => 0 }).viewSnapshot(e.part, view);
    return typeof m?.render === "function" && snapshot ? String(m.render(snapshot)) : "";
  };
  /** @type {Array<{ view: string, a: string, b: string }>} */
  const pictures = [];
  for (const [name, v] of drawn) pictures.push({ view: name, a: await markup(one, name, v), b: await markup(two, name, v) });
  const waveformAndSpectrum = pictures.find(({ a }) => { const s = shapesIn(a); return s.traces >= 2 || (s.traces >= 1 && s.bars >= 16) || s.bars >= 64; });
  if (!waveformAndSpectrum) { fail("T717", `${CODES.T717}: no render view's markup holds two traces (a polyline or path of at least 24 points), or a trace and a bar chart`); return; }
  if (waveformAndSpectrum.a === waveformAndSpectrum.b) fail("T717", `view ${waveformAndSpectrum.view} draws the same picture for ${one.path} and ${two.path}: it does not follow the patch`);
}
