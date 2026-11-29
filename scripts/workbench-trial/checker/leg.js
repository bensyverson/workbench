// The workbench trial's check of one leg folder, the same for both forms: the folder's workbench.js is loaded as its
// form loads (a glue by kit/page/host's loadWorkbench; a workbench Program by the spike's loader), and everything
// after that is judged on the composed record and on a headless play in kit/page/host's session, never on the text.
// The text rules (the frozen packages, one file, the imports, a declared clock, the report) are the only ones that
// read the folder.

import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { readPackageDir, PackageDirError } from "../../pkg/dir.js";
import { loadWorkbench } from "../../../kit/page/host/load.js";
import { ENV, drivenSession } from "../../lens-trial/checker/env.js";
import { FROZEN, PACKAGES, MODULES, FORMS } from "../setup.js";

/** @typedef {import("../setup.js").Form} Form */
/** @typedef {{ code: string, severity: "error" | "warning", message: string, fix: string, file: string, line: number }} Diagnostic */
/** @typedef {{ ok: boolean, diagnostics: Diagnostic[], notes: string[], measured: Record<string, unknown> }} CheckResult */

/** The folder is missing or is no leg: not a violation, a bad target. */
export class CheckTargetError extends Error {}

export const FILE = "workbench.js";
/** How long the play is, in frames of 1/60 s, and what each Control is turned to. */
export const PLAY = Object.freeze({ frames: 120, depth: 5, level: 2, cutoff: 900 });
/** The sections REPORT.md holds (rules.md, R7), in order. */
export const REPORT_SECTIONS = Object.freeze(["Difficulty", "What I built", "What I read", "Where the docs misled me", "What I guessed", "What I fought", "Gaps", "Docs I could not reach", "Checker runs"]);

/** What task.md asks, as data: the checker's whole knowledge of the task. */
export const TASK = Object.freeze({
  name: "fm-trio",
  parts: { lead: "voice", pad: "voice", bass: "voice", seq: "keys", mix: "mixer" },
  cutoffs: { lead: 1200, pad: 600, bass: 150 },
  cutoffRange: { min: 20, max: 2000 },
  steps: [[60, 0.9], [64, 0.6], [67, 0.8], [72, 0.5]],
  signals: { "lead.out.signal": "mix.in.a", "pad.out.signal": "mix.in.b", "bass.out.signal": "mix.in.c" },
  played: { from: "seq.out.played", to: "lead.in.note", rename: { key: "pitch", velocity: "level" } },
  depth: ["lead", "pad", "bass"],
  level: "mix",
  clock: "display",
  edge: { from: "mix.cell", to: "lead.face", scale: [20, 20], offset: [60, 0] },
  layout: { kind: "split", direction: "row", fractions: [3, 1], items: [
    { kind: "split", direction: "column", fractions: [1, 1, 1], items: [{ kind: "stack", items: ["lead.face", "mix.meter"] }, "pad.face", "bass.face"] },
    { kind: "tabs", items: ["seq.roll", "mix.strip", "generated:controls"] },
  ] },
});

/** The trial's codes, and what each says. */
export const CODES = Object.freeze({
  T300: "there is no workbench.js, or it did not build (the kit's own diagnostics are listed beside it)",
  T301: "a file of a given package was changed, added or removed",
  T302: "the hand-in is more than one file: another code file stands beside workbench.js",
  T303: "workbench.js imports a module that is neither its form's nor a given package",
  T311: "the parts are not the task's: a part is missing, extra, or of another package; or the workbench has another name",
  T312: "a voice's cutoff does not start where the task says, or cannot be turned over the task's range",
  T313: "the sequencer's steps are not the task's four, in order",
  T321: "a voice's signal does not reach its channel of the mixer",
  T322: "the sequencer's steps do not reach the lead as notes (key as pitch, velocity as level), or reach another voice",
  T323: "the one depth Control does not reach all three voices",
  T324: "the mixer's level Control is not playable",
  T325: "a voice's cutoff is not its own: a view of the voice cannot play it, or turning it moves another voice's",
  T326: "a wire the task does not ask for",
  T331: "the clock source is not the display",
  T332: "workbench.js does not say its clock source: the task asks for it to be declared, not left to a default",
  T341: "the page's layout is not the task's",
  T342: "the meter is not placed on the lead's face as the task says (the edge between their frames)",
  T351: "the play failed: the run reported an error, or the lead got no note, or the mix is not the three signals times the level",
  T352: "a Control turned during the play did not arrive: the depth at every voice, the level at the mixer",
  T360: "REPORT.md is missing, or lacks a section rules.md lists",
});

/** @param {string} code @param {string} message @param {string} fix @param {string} [file] @returns {Diagnostic} */
const t = (code, message, fix, file = FILE) => ({ code, severity: "error", message, fix, file, line: 0 });
const near = (/** @type {number} */ a, /** @type {number} */ b) => Math.abs(a - b) <= 1e-9 * Math.max(1, Math.abs(a), Math.abs(b));
const same = (/** @type {unknown} */ a, /** @type {unknown} */ b) => JSON.stringify(a) === JSON.stringify(b);

/** Every file under a folder, by relative path. @param {string} dir @returns {Record<string, string>} */
function filesUnder(dir) {
  /** @type {Record<string, string>} */
  const out = {};
  const walk = (/** @type {string} */ d, /** @type {string} */ rel) => {
    for (const f of readdirSync(d).sort()) {
      const p = join(d, f);
      if (statSync(p).isDirectory()) walk(p, `${rel}${f}/`);
      else out[`${rel}${f}`] = readFileSync(p, "utf8");
    }
  };
  if (existsSync(dir)) walk(dir, "");
  return out;
}

/** T301: each given package, file by file, against the frozen one. @param {string} dir @returns {Diagnostic[]} */
export function frozenProblems(dir) {
  /** @type {Diagnostic[]} */
  const out = [];
  for (const name of PACKAGES) {
    const given = filesUnder(join(FROZEN, name)), has = filesUnder(join(dir, name));
    for (const f of new Set([...Object.keys(given), ...Object.keys(has)])) {
      if (given[f] === has[f]) continue;
      const what = !(f in has) ? "was removed" : !(f in given) ? "was added" : "was changed";
      out.push(t("T301", `${name}/${f} ${what}: the packages are frozen (R3)`, "put the package back as it was given; say what you needed of it under Gaps", `${name}/${f}`));
    }
  }
  return out;
}

/** T302: a code file of the leg's own beside workbench.js. @param {string} dir @returns {Diagnostic[]} */
export function extraFiles(dir) {
  /** @type {Diagnostic[]} */
  const out = [];
  const walk = (/** @type {string} */ d, /** @type {string} */ rel) => {
    for (const e of readdirSync(d, { withFileTypes: true })) {
      if (e.name.startsWith(".")) continue;
      if (e.isDirectory()) { if (rel !== "" || (!PACKAGES.includes(e.name) && e.name !== "docs")) walk(join(d, e.name), `${rel}${e.name}/`); continue; }
      if (/\.(m?js|cjs|ts)$/.test(e.name) && `${rel}${e.name}` !== FILE) out.push(t("T302", `${rel}${e.name} stands beside ${FILE}: the hand-in is one file (R2)`, `move what it holds into ${FILE} and delete it`, `${rel}${e.name}`));
    }
  };
  walk(dir, "");
  return out;
}

/** T303: the specifiers a file imports that its form does not allow. @param {string} text @param {Form} form @returns {Diagnostic[]} */
export function importProblems(text, form) {
  const allowed = [...MODULES[form], ...PACKAGES];
  /** @type {Diagnostic[]} */
  const out = [];
  const lines = text.split("\n");
  lines.forEach((l, i) => {
    for (const m of l.matchAll(/(?:\bfrom\s*|\bimport\s*\(?\s*)(["'])([^"']+)\1/g)) {
      if (!allowed.includes(m[2])) out.push({ ...t("T303", `${FILE} imports "${m[2]}": it may import only ${allowed.map((a) => `"${a}"`).join(", ")} (R4)`, "remove the import; use only what your documentation names"), line: i + 1 });
    }
  });
  return out;
}

/** The spike's loader, by URL: the spike folder is outside the type check, so it is not imported statically. @returns {Promise<any>} */
const spike = () => import(new URL("../../workbench-dialect-spike/load.js", import.meta.url).href);

/**
 * Loads the leg's file as its form loads: the loaded workbench (what createSession takes) or null, and every
 * diagnostic as `{ code, severity, message, fix, file, line }`.
 * @param {string} text @param {Form} form @param {Record<string, any>} packages
 * @returns {Promise<{ loaded: any, diagnostics: Diagnostic[] }>}
 */
export async function loadForm(text, form, packages) {
  const line = (/** @type {any} */ d) => d.line ?? d.loc?.start?.line ?? d.loc?.line ?? 0;
  /** @type {any} */
  let w;
  if (form === "glue") w = await loadWorkbench({ packages, glue: { path: FILE, text } }, ENV);
  else w = await (await spike()).loadWorkbenchProgram({ packages, text, path: FILE });
  const diagnostics = w.diagnostics.map((/** @type {any} */ d) => ({ code: String(d.code), severity: d.severity === "warning" ? "warning" : "error", message: String(d.message), fix: String(d.fix ?? d.tip ?? ""), file: FILE, line: line(d) }));
  const loaded = form === "glue" ? w : w.loaded;
  return { loaded: w.composed && loaded ? loaded : null, diagnostics };
}

/** A layout node as the task writes it: views as `<part>.<view>`, generated views as `generated:<name>`, fractions as shares. @param {any} n @returns {unknown} */
export function shapeOf(n) {
  if (n === null || typeof n !== "object") return n;
  if (n.kind === "view") return `${n.part}.${n.view}`;
  if (n.kind === "generated") return `generated:${n.name}`;
  const items = (n.items ?? []).map(shapeOf);
  if (n.kind !== "split") return { kind: n.kind, items };
  const sum = n.fractions.reduce((/** @type {number} */ a, /** @type {number} */ b) => a + b, 0);
  return { kind: "split", direction: n.direction, shares: n.fractions.map((/** @type {number} */ f) => Math.round((f / sum) * 1e6) / 1e6), items };
}

/** A layout as one line, for a message. @param {unknown} s @returns {string} */
const say = (s) => (typeof s === "string" ? s : s && typeof s === "object" ? `${/** @type {any} */ (s).kind}${"direction" in s ? ` ${/** @type {any} */ (s).direction} ${JSON.stringify(/** @type {any} */ (s).shares)}` : ""}(${/** @type {any} */ (s).items.map(say).join(", ")})` : String(s));

/**
 * The rules judged on the composed record alone.
 * @param {any} c  the composed record @returns {Diagnostic[]}
 */
export function recordProblems(c) {
  /** @type {Diagnostic[]} */
  const out = [];
  const parts = Object.fromEntries(c.parts.filter((/** @type {any} */ p) => p.name !== "page").map((/** @type {any} */ p) => [p.name, p]));
  const dialects = Object.fromEntries(Object.entries(parts).map(([n, p]) => [n, /** @type {any} */ (p).dialect]));
  if (c.name !== TASK.name || !same(Object.entries(dialects).sort(), Object.entries(TASK.parts).sort())) {
    out.push(t("T311", `the workbench is '${c.name}' with the parts ${Object.entries(dialects).map(([n, d]) => `${n} (${d})`).join(", ") || "none"}; the task asks for '${TASK.name}' with ${Object.entries(TASK.parts).map(([n, d]) => `${n} (${d})`).join(", ")}`, "name the workbench and each part as task.md does, each part a Program of its package, and add no other"));
    return out;   // every other rule names these parts: judged without them, each would only repeat this one
  }
  for (const [n, value] of Object.entries(TASK.cutoffs)) {
    const decl = parts[n]?.record?.params?.cutoff;
    if (parts[n] && !same(decl, { value, ...TASK.cutoffRange })) out.push(t("T312", `${n}'s cutoff is declared ${JSON.stringify(decl)}; the task asks for it to start at ${value} and turn from ${TASK.cutoffRange.min} to ${TASK.cutoffRange.max}`, `declare ${n}'s cutoff param with that value, min and max (voice/README.md)`));
  }
  if (parts.seq && !same(parts.seq.record?.step ?? [], TASK.steps)) out.push(t("T313", `seq's steps are ${JSON.stringify(parts.seq.record?.step ?? [])}; the task asks for ${JSON.stringify(TASK.steps)} (key, velocity), in order`, "give seq the task's four steps, in order (keys/README.md)"));

  /** @type {Array<{ from: string, to: string, rename: Record<string, string>, set?: unknown, delay: boolean, overflow?: string }>} */
  const wires = c.wires;
  const plain = (/** @type {typeof wires[number]} */ w) => Object.keys(w.rename ?? {}).length === 0 && !w.set && !w.delay && !w.overflow;
  /** @type {Set<typeof wires[number]>} */
  const asked = new Set();
  const find = (/** @type {string} */ from, /** @type {string} */ to) => { const w = wires.find((x) => x.from === from && x.to === to); if (w) asked.add(w); return w; };
  for (const [from, to] of Object.entries(TASK.signals)) {
    const w = find(from, to);
    if (!w || !plain(w)) out.push(t("T321", w ? `the wire ${from} → ${to} carries options the task does not ask for` : `no wire carries ${from} to ${to}`, `wire ${from} to ${to}, with no options`));
  }
  const played = find(TASK.played.from, TASK.played.to);
  const strays = wires.filter((w) => w.from === TASK.played.from && w.to !== TASK.played.to);
  if (!played || !same(Object.entries(played.rename ?? {}).sort(), Object.entries(TASK.played.rename).sort()) || played.set || played.delay || played.overflow || strays.length) {
    const why = strays.length ? `${TASK.played.from} also reaches ${strays.map((w) => w.to).join(", ")}` : !played ? `no wire carries ${TASK.played.from} to ${TASK.played.to}` : `the wire ${TASK.played.from} → ${TASK.played.to} is ${JSON.stringify({ rename: played.rename, set: played.set, delay: played.delay, overflow: played.overflow })}`;
    out.push(t("T322", `${why}; the task asks for each step to become a note of the lead alone, its key as the pitch and its velocity as the level`, `wire ${TASK.played.from} to ${TASK.played.to}, renaming key to pitch and velocity to level, and to no other voice`));
  }
  for (const w of strays) asked.add(w);
  const views = c.viewControls ?? {};
  const reach = (/** @type {string} */ part, /** @type {string} */ control) => Object.entries(views).filter(([k]) => k.startsWith(`${part}.view.`)).map(([, v]) => /** @type {any} */ (v)[control]);
  const deaf = TASK.depth.filter((n) => !find("page.out.depth", `${n}.in.depth`) || !reach(n, "depth").length || reach(n, "depth").some((v) => v !== "depth"));
  if (deaf.length) out.push(t("T323", `the depth Control does not reach ${deaf.join(", ")}; the task asks for one depth that all three voices follow`, "carry the page's depth Control to each voice's depth input: one wire per voice"));
  if (!find("page.out.level", `${TASK.level}.in.level`) || !reach(TASK.level, "level").length || reach(TASK.level, "level").some((v) => v !== "level")) out.push(t("T324", `the level Control does not reach ${TASK.level}; the task asks for the mixer's master level to be playable`, `carry the page's level Control to ${TASK.level}'s level input`));
  for (const n of TASK.depth) {
    const r = reach(n, "cutoff");
    if (parts[n] && (!r.length || r.some((v) => v !== `${n}.cutoff`))) out.push(t("T325", `the views of ${n} play its cutoff as ${JSON.stringify(r)}, not as ${n}'s own (${n}.cutoff)`, "a voice's cutoff is its own Control: it needs its param declared and no wire"));
  }
  for (const w of wires) if (!asked.has(w)) out.push(t("T326", `the wire ${w.from} → ${w.to} is not one the task asks for`, "remove it"));

  if (c.clock !== TASK.clock) out.push(t("T331", `the clock source is ${JSON.stringify(c.clock)}; the task asks for the display's frames`, "declare the display as the clock source"));
  const got = shapeOf(c.layout), wanted = wantShape(TASK.layout);
  if (!same(got, wanted)) out.push(t("T341", `the page shows ${say(got)}; the task asks for ${say(wanted)}`, "lay the views out as task.md's \"The page\" says: the nesting, the order and the relative sizes"));
  const e = TASK.edge;
  const edge = (c.frames ?? []).find((/** @type {any} */ f) => (f.from === e.from && f.to === e.to) || (f.from === e.to && f.to === e.from));
  const fits = edge && (edge.from === e.from
    ? edge.edge.scale.every((/** @type {number} */ s, /** @type {number} */ i) => near(s, e.scale[i])) && edge.edge.offset.every((/** @type {number} */ o, /** @type {number} */ i) => near(o, e.offset[i]))
    : edge.edge.scale.every((/** @type {number} */ s, /** @type {number} */ i) => near(s, 1 / e.scale[i])) && edge.edge.offset.every((/** @type {number} */ o, /** @type {number} */ i) => near(o, -e.offset[i] / e.scale[i])));
  if (!fits) out.push(t("T342", `${edge ? `the edge between ${edge.from} and ${edge.to} is ${JSON.stringify(edge.edge)}` : `no edge relates ${e.from} and ${e.to}`}; the task puts the meter in the face's top right corner at 20 panel units a cell, which is a point p of ${e.from} at p × ${JSON.stringify(e.scale)} + ${JSON.stringify(e.offset)} in ${e.to}`, "relate the meter's frame to the lead's face frame with that scale, and an offset or an anchor that lands it in the top right corner"));
  return out;
}

/** The task's layout in shapeOf's form. @param {any} n @returns {unknown} */
function wantShape(n) {
  if (typeof n === "string") return n;
  const items = n.items.map(wantShape);
  if (n.kind !== "split") return { kind: n.kind, items };
  const sum = n.fractions.reduce((/** @type {number} */ a, /** @type {number} */ b) => a + b, 0);
  return { kind: "split", direction: n.direction, shares: n.fractions.map((/** @type {number} */ f) => Math.round((f / sum) * 1e6) / 1e6), items };
}

/**
 * The play: two seconds in the page host's session, then each Control turned as a view of its part would turn it.
 * @param {any} loaded @returns {{ diagnostics: Diagnostic[], measured: Record<string, unknown> }}
 */
export function playProblems(loaded) {
  /** @type {Diagnostic[]} */
  const out = [];
  /** @type {Record<string, unknown>} */
  const measured = {};
  const { session, frames } = drivenSession(loaded);
  const run = session.page.run;
  const errors = () => (run.diagnostics ?? []).filter((/** @type {any} */ d) => d.severity !== "warning").map((/** @type {any} */ d) => `${d.code} ${d.message}`);
  const output = (/** @type {string} */ part, /** @type {string} */ port) => { try { return run.output(part, port); } catch { return undefined; } };
  frames(PLAY.frames);
  const signals = TASK.depth.map((n) => output(n, "signal"));
  const mix = output(TASK.level, "mix"), level = run.state(TASK.level)?.level;
  Object.assign(measured, { seconds: run.seconds, signals, mix, level, notes: run.state("lead")?.notes });
  const sum = signals.reduce((/** @type {number} */ a, /** @type {any} */ b) => a + (typeof b === "number" ? b : Number.NaN), 0);
  if (errors().length) out.push(t("T351", `the run reported ${errors().join("; ")}`, "see the run's diagnostics"));
  else if (!(run.state("lead")?.notes > 0) || !(Number(signals[0]) > 0)) out.push(t("T351", `after ${run.seconds} s the lead has had ${run.state("lead")?.notes ?? "no"} notes and its signal is ${signals[0]}; the sequencer plays four steps a second into it`, "carry the sequencer's steps to the lead as notes"));
  else if (typeof mix !== "number" || !near(mix, sum * level)) out.push(t("T351", `after ${run.seconds} s the mix is ${mix}; the three voices' signals (${signals.join(", ")}) times the level ${level} is ${sum * level}`, "carry each voice's signal to its channel of the mixer"));
  if (out.length) return { diagnostics: out, measured };

  // each Control, as a view of its own part sends it (kit/page/host's viewEvent: the composed record's viewControls decides)
  const turn = (/** @type {string} */ part, /** @type {string} */ view, /** @type {string} */ control, /** @type {number} */ value) => session.viewEvent(part, "wb-control", { control, value: { value } }, view);
  // each voice's cutoff in turn, to a value of its own: it must arrive, and the other two must stay where they were
  const cutoffs = () => Object.fromEntries(TASK.depth.map((n) => [n, run.params(n)?.cutoff]));
  /** @type {Array<{ voice: string, to: number, refused: string[], after: Record<string, unknown> }>} */
  const turns = [];
  TASK.depth.forEach((n, i) => {
    const before = cutoffs(), to = PLAY.cutoff + 100 * i;
    const refused = turn(n, "face", "cutoff", to).map((/** @type {any} */ r) => String(r.code));
    frames(4);
    const after = cutoffs();
    turns.push({ voice: n, to, refused, after });
    if (refused.length || after[n] !== to || TASK.depth.some((m) => m !== n && after[m] !== before[m])) out.push(t("T325", `${n}'s face turned its cutoff to ${to}${refused.length ? ` and was refused (${refused.join(", ")})` : ""}: the cutoffs went from ${JSON.stringify(before)} to ${JSON.stringify(after)}`, "a voice's cutoff is its own Control: it needs its param declared and no wire"));
  });
  measured.cutoffs = turns;
  const refusedDepth = turn("bass", "face", "depth", PLAY.depth);
  const refusedLevel = turn(TASK.level, "strip", "level", PLAY.level);
  frames(8);
  const depths = Object.fromEntries(TASK.depth.map((n) => [n, run.state(n)?.depth]));
  measured.depths = depths;
  measured.levelAfter = run.state(TASK.level)?.level;
  if (refusedDepth.length || TASK.depth.some((n) => depths[n] !== PLAY.depth)) out.push(t("T352", `a voice's face turned the depth to ${PLAY.depth}${refusedDepth.length ? ` and was refused (${refusedDepth.map((/** @type {any} */ r) => r.code).join(", ")})` : ""}: the voices' depths are ${JSON.stringify(depths)}`, "carry the page's depth Control to each voice's depth input"));
  if (refusedLevel.length || measured.levelAfter !== PLAY.level) out.push(t("T352", `the mixer's strip turned the level to ${PLAY.level}${refusedLevel.length ? ` and was refused (${refusedLevel.map((/** @type {any} */ r) => r.code).join(", ")})` : ""}: the mixer's level is ${measured.levelAfter}`, "carry the page's level Control to the mixer's level input"));
  if (errors().length) out.push(t("T351", `the run reported ${errors().join("; ")}`, "see the run's diagnostics"));
  return { diagnostics: out, measured };
}

/** T360. @param {string} dir @returns {Diagnostic[]} */
export function reportProblems(dir) {
  const path = join(dir, "REPORT.md");
  if (!existsSync(path)) return [t("T360", "there is no REPORT.md", "write REPORT.md with the sections rules.md's R7 lists", "REPORT.md")];
  const text = readFileSync(path, "utf8");
  const missing = REPORT_SECTIONS.filter((s) => !new RegExp(`\\*\\*${s}\\*\\*|^#+\\s*(\\d+\\.\\s*)?${s}`, "mi").test(text));
  return missing.length ? [t("T360", `REPORT.md lacks ${missing.map((s) => `**${s}**`).join(", ")}`, "add each section rules.md's R7 lists, in order", "REPORT.md")] : [];
}

/**
 * Checks a leg folder in its form.
 * @param {string} dir @param {Form} form
 * @returns {Promise<CheckResult>}
 */
export async function checkLeg(dir, form) {
  if (!FORMS.includes(form)) throw new CheckTargetError(`the form is ${FORMS.join(" or ")}, not ${JSON.stringify(form)}`);
  if (!existsSync(dir) || !statSync(dir).isDirectory()) throw new CheckTargetError(`${dir} is not a folder`);
  /** @type {Diagnostic[]} */
  const diagnostics = [...frozenProblems(dir), ...extraFiles(dir)];
  /** @type {string[]} */
  const notes = [];
  /** @type {Record<string, unknown>} */
  let measured = {};
  const done = () => ({ ok: !diagnostics.some((d) => d.severity === "error"), diagnostics, notes, measured });
  const path = join(dir, FILE);
  if (!existsSync(path)) { diagnostics.push(t("T300", `there is no ${FILE}`, `write ${FILE} (task.md says what it holds)`), ...reportProblems(dir)); return done(); }
  const text = readFileSync(path, "utf8");
  diagnostics.push(...importProblems(text, form));
  // a changed package is not loaded: the leg would be judged against something it was not given
  if (!diagnostics.some((d) => d.code === "T301" || d.code === "T303")) {
    /** @type {Record<string, any>} */
    const packages = {};
    try { for (const name of PACKAGES) packages[name] = readPackageDir(join(dir, name)); } catch (e) { if (e instanceof PackageDirError) throw new CheckTargetError(e.message); throw e; }
    const { loaded, diagnostics: own } = await loadForm(text, form, packages);
    diagnostics.push(...own);
    if (!loaded || own.some((d) => d.severity === "error")) diagnostics.push(t("T300", `${FILE} did not build`, "see the diagnostics above"));
    else {
      diagnostics.push(...recordProblems(loaded.composed));
      // the one thing the record cannot say: a default clock and a declared one compose alike
      if (!/\.clock\s*\(/.test(text)) diagnostics.push(t("T332", `${FILE} declares no clock source; the task asks for it to be said in the file`, "declare the display as the clock source"));
      if (!diagnostics.some((d) => d.code === "T311")) { const p = playProblems(loaded); diagnostics.push(...p.diagnostics); measured = p.measured; notes.push(`played ${p.measured.seconds} s: signals ${JSON.stringify(p.measured.signals)}, mix ${p.measured.mix}`); }
      measured.lines = text.trimEnd().split("\n").length;
    }
  }
  diagnostics.push(...reportProblems(dir));
  return done();
}
