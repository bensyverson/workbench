// The Grotesk trial's check of one leg's hand-in (workbench.js, one package folder, REPORT.md): it loads the workbench as
// the page does, then does to it what a person would: types a word, drags each Grip, asks for the export, and changes
// the stem width in the source. It decides nothing about the kit; a leg's names are never assumed.

import { readdir, readFile, stat } from "node:fs/promises";
import { join } from "node:path";
import { parsePlist, PlistError } from "./plist.js";
import { glyphsOf, flatCoordinates, inkArea } from "./glyphs.js";
import { CODES, GAPS } from "./codes.js";
import { drag, exportFile, gripsOf, markupOf, open, outlineKey, pathsOf, textControls, textOf, type } from "./drive.js";
import { codeFiles, forbiddenIn, mutateStem, pageOffersActions, reportOf, withoutNumbers } from "./scan.js";

/** The glyph definitions the task asks for, at least. */
export const MIN_GLYPHS = 6;

/** @typedef {{ code: string, message: string, file?: string, line?: number }} Finding */

export class CheckTargetError extends Error {}

/**
 * @param {string} dir  the leg's folder
 * @returns {Promise<{ violations: Finding[], gaps: Array<{ code: string, message: string }>, reported: string[], notes: string[], measured: Record<string, unknown> }>}
 */
export async function checkLeg(dir) {
  try { if (!(await stat(dir)).isDirectory()) throw new Error("not a folder"); } catch { throw new CheckTargetError(`${dir} is not a folder`); }
  /** @type {Finding[]} */
  const violations = [];
  /** @type {Array<{ code: string, message: string }>} */
  const gaps = [];
  /** @type {string[]} */
  const notes = [];
  /** @type {Record<string, unknown>} */
  const measured = {};
  /** @param {string} code @param {string} message @param {Partial<Finding>} [at] */
  const fail = (code, message, at = {}) => { violations.push({ code, message, ...at }); };

  const packages = [];
  for (const e of await readdir(dir, { withFileTypes: true })) {
    if (e.isDirectory() && !e.name.startsWith(".") && (await stat(join(dir, e.name, "wb-package.json")).then(() => true, () => false))) packages.push(e.name);
  }
  const workbench = join(dir, "workbench.js");
  const hasWorkbench = await stat(workbench).then((s) => s.isFile(), () => false);
  if (!hasWorkbench) fail("G100", "there is no workbench.js");
  if (packages.length !== 1) fail("G100", `the folder holds ${packages.length} package folders (a folder with a wb-package.json); it needs exactly one`);

  await reportCheck(dir, fail, measured);
  if (!hasWorkbench) return finish();

  // the network and Node built-ins, in every code file
  for (const file of await codeFiles(dir, packages)) {
    const text = await readFile(file, "utf8").catch(() => "");
    for (const h of forbiddenIn(text)) fail("G102", `${h.what}: a workbench runs in a browser tab with no network and no Node`, { file: file.slice(dir.length + 1), line: h.line });
  }

  const leg = await open(workbench);
  const errors = leg.opened.core.diagnostics().filter((d) => d.severity === "error");
  for (const d of errors) fail("G101", `${d.code} ${d.message}${d.fix ? `\n  fix: ${d.fix}` : ""}`, { ...(d.file ? { file: d.file } : {}), ...(d.line ? { line: d.line } : {}) });
  const running = leg.opened.core.status === "running" && !!leg.opened.core.run;
  if (!running) { if (!errors.length) fail("G101", `the workbench is ${leg.opened.core.status}, not running`); return finish(); }
  const warnings = leg.opened.core.diagnostics().filter((d) => d.severity !== "error");
  if (warnings.length) notes.push(`${warnings.length} warning${warnings.length === 1 ? "" : "s"} at load (${[...new Set(warnings.map((w) => w.code))].join(", ")}): read them with wb`);

  const base = markupOf(leg);
  const text0 = textOf(leg);

  // the export, on the run as it stands
  const exported = await exportFile(leg);
  /** @type {import("./glyphs.js").Glyph[] | null} */
  let glyphs = null;
  if (!exported.declared) fail("G130", CODES.G130.what);
  else if (exported.error) fail("G131", exported.error);
  else if (exported.file) glyphs = judgeExport(exported.file, fail);
  measured.glyphs = glyphs?.length ?? 0;

  // a typed word
  const letters = (glyphs ?? []).map((g) => g.name).filter((n) => [...n].length === 1);
  const wordA = (letters.slice(0, 3).join("") || "abc");
  const wordB = ([...letters].reverse().slice(0, 3).join("") || "xyz") === wordA ? [...letters].reverse().slice(1).join("") + letters[0] : ([...letters].reverse().slice(0, 3).join("") || "xyz");
  const controls = textControls(leg);
  measured.textControls = controls.length;
  if (!controls.length) fail("G110", CODES.G110.what);
  else {
    const control = controls[0];
    const refused = await type(leg, control.name, wordA);
    const marksA = markupOf(leg);
    if (refused.length) fail("G111", `${control.name}: ${refused.map((r) => `${r.code} ${r.message}`).join("; ")}`);
    else {
      await type(leg, control.name, wordB);
      const marksB = markupOf(leg);
      const drawsPaths = Object.values({ ...base, ...marksA, ...marksB }).some((m) => pathsOf(m).length > 0);
      if (!drawsPaths) fail("G112", CODES.G112.what);
      else if (outlineKey(marksA) === outlineKey(marksB)) fail("G113", `${CODES.G113.what} (typed "${wordA}", then "${wordB}")`);
      measured.words = [wordA, wordB];
    }
  }

  // each Grip, on a fresh page each
  const grips = gripsOf(leg);
  measured.grips = grips.length;
  if (grips.length < 2) fail("G120", `${CODES.G120.what} (${grips.length} found)`);
  const outlineBefore = outlineKey(base);
  for (const g of grips) {
    const label = `Grip ${g.grip}${g.index ? `[${g.index}]` : ""}`;
    if (g.disabled) { fail("G122", `${label} is disabled: ${g.disabled}`); continue; }
    if (!g.to.startsWith("arg.")) { fail("G121", `${label} targets ${JSON.stringify(g.to)}`); continue; }
    const extent = g.frame ?? { min: [0, 0], max: [100, 100] };
    const step = [(extent.max[0] - extent.min[0]) / 40, (extent.max[1] - extent.min[1]) / 40];
    let wrote = false;
    let why = "";
    for (const d of [[step[0], 0], [-step[0], 0], [0, step[1]], [0, -step[1]]]) {
      const l = await open(workbench);
      const gr = gripsOf(l).find((x) => x.grip === g.grip && x.index === g.index);
      if (!gr) { why = "the Grip is not there on a fresh page"; break; }
      const was = textOf(l);
      const refused = await drag(l, gr, d);
      const now = textOf(l);
      if (refused.length) why = refused.map((r) => `${r.code} ${r.message}`).join("; ");
      if (now === was) continue;
      wrote = true;
      if (withoutNumbers(now) !== withoutNumbers(was)) { fail("G122", `${label}: the drag changed more than a number literal in the text`); break; }
      if (outlineKey(markupOf(l)) === outlineBefore) fail("G123", `${label}: ${CODES.G123.what}`);
      const after = await exportFile(l);
      const before = exported.file ? new TextDecoder().decode(exported.file.bytes) : null;
      if (before !== null && after.file && new TextDecoder().decode(after.file.bytes) === before) fail("G124", `${label}: ${CODES.G124.what}`);
      break;
    }
    if (!wrote) fail("G122", `${label}: ${CODES.G122.what}${why ? `: ${why}` : ""}`);
  }

  // a typed word across a Grip's write-back: the word typed before the drag and typed after it must give one picture
  const writable = (/** @type {ReturnType<typeof gripsOf>[number]} */ x) => x.to.startsWith("arg.") && !x.disabled;
  if (controls.length && grips.some(writable) && !violations.some((v) => v.code === "G122")) {
    /** @type {string[]} */
    const pictures = [];
    for (const dragFirst of [false, true]) {
      const l = await open(workbench);
      const gr = gripsOf(l).find(writable);
      const control = textControls(l)[0];
      if (!gr || !control) break;
      const by = [gr.frame ? (gr.frame.max[0] - gr.frame.min[0]) / 40 : 1, 0];
      if (dragFirst) { await drag(l, gr, by); await type(l, control.name, wordA); } else { await type(l, control.name, wordA); await drag(l, gr, by); }
      pictures.push(JSON.stringify(markupOf(l)));
    }
    if (pictures.length === 2 && pictures[0] !== pictures[1]) {
      if (controls[0].to) fail("G125", CODES.G125.what);
      else gaps.push({ code: "KG02", message: GAPS.KG02.what });
    }
  }

  // the stem width in the source: no hardcoded outlines
  if (glyphs && text0) await mutation(workbench, text0, glyphs, fail, notes, measured);

  // a metrics table or an interpolation check
  const shown = tableShown(leg, base);
  measured.tableRows = shown.rows;
  if (shown.rows < MIN_GLYPHS && !shown.interpolation) fail("G150", CODES.G150.what);

  return finish();

  async function finish() {
    if (!(await pageOffersActions())) gaps.unshift({ code: "KG01", message: GAPS.KG01.what });
    const reported = (await readReport(dir)).gaps;
    return { violations, gaps, reported, notes, measured };
  }
}

/** @param {string} dir */
async function readReport(dir) {
  const text = await readFile(join(dir, "REPORT.md"), "utf8").catch(() => null);
  return text === null ? { text: null, missing: [], gaps: [] } : { text, ...reportOf(text) };
}

/** @param {string} dir @param {(code: string, message: string, at?: Partial<Finding>) => void} fail @param {Record<string, unknown>} measured */
async function reportCheck(dir, fail, measured) {
  const r = await readReport(dir);
  if (r.text === null) fail("G160", "there is no REPORT.md");
  else if (r.missing.length) fail("G160", `REPORT.md lacks: ${r.missing.join(", ")}`);
  measured.reportedGaps = r.gaps.length;
}

/**
 * The export as glyphs, or null with its violations said.
 * @param {{ name: string, bytes: Uint8Array }} file @param {(code: string, message: string, at?: Partial<Finding>) => void} fail
 * @returns {import("./glyphs.js").Glyph[] | null}
 */
function judgeExport(file, fail) {
  if (!/\.glyphs$/.test(file.name)) fail("G132", `the file is named ${JSON.stringify(file.name)}`);
  let doc;
  try { doc = parsePlist(new TextDecoder().decode(file.bytes)); } catch (e) { fail("G133", e instanceof PlistError ? e.message : String(e)); return null; }
  let glyphs;
  try { glyphs = glyphsOf(doc); } catch (e) { fail("G134", e instanceof Error ? e.message : String(e)); return null; }
  if (glyphs.length < MIN_GLYPHS) fail("G134", `${glyphs.length} glyph definitions; the task asks for at least ${MIN_GLYPHS}`);
  const open = glyphs.filter((g) => !g.paths.some((p) => p.closed && p.nodes.length >= 3)).map((g) => g.name);
  if (open.length) fail("G135", `no closed path of three or more nodes in: ${open.join(", ")}`);
  if (!glyphs.some((g) => g.paths.some((p) => p.nodes.some((n) => /CURVE$/.test(n.type))))) fail("G136", CODES.G136.what);
  return glyphs;
}

/**
 * Changes the stem width literal in the source, loads that, and compares what it exports with the leg's.
 * @param {string} workbench @param {string} text @param {import("./glyphs.js").Glyph[]} base
 * @param {(code: string, message: string, at?: Partial<Finding>) => void} fail @param {string[]} notes @param {Record<string, unknown>} measured
 */
async function mutation(workbench, text, base, fail, notes, measured) {
  const first = mutateStem(text, 1.4);
  if (first.count === 0) { fail("G140", CODES.G140.what); return; }
  for (const factor of [1.4, 0.7]) {
    const { text: changed } = mutateStem(text, factor);
    const leg = await open(workbench, changed);
    if (leg.opened.core.status !== "running" || leg.opened.core.diagnostics().some((d) => d.severity === "error")) continue;
    const got = await exportFile(leg);
    if (!got.file) { notes.push(`the stem mutation (x${factor}) loaded, but its export gave no file${got.error ? `: ${got.error}` : ""}`); return; }
    let mutated;
    try { mutated = glyphsOf(parsePlist(new TextDecoder().decode(got.file.bytes))); } catch { notes.push("the stem mutation's export did not parse"); return; }
    const was = new Map(flatCoordinates(base));
    const changedNames = flatCoordinates(mutated).filter(([name, c]) => JSON.stringify(c) !== JSON.stringify(was.get(name))).map(([name]) => name);
    measured.stemMutation = { factor, literals: first.count, changed: changedNames };
    if (!changedNames.length) { fail("G141", CODES.G141.what); return; }
    if (changedNames.length < 2) { fail("G142", `${CODES.G142.what} (only ${changedNames.join(", ")})`); return; }
    const byName = new Map(base.map((g) => [g.name, g]));
    const signs = new Set(mutated.filter((g) => changedNames.includes(g.name)).map((g) => Math.sign(Math.abs(inkArea(g)) - Math.abs(inkArea(/** @type {any} */ (byName.get(g.name)))))).filter((s) => s !== 0));
    if (signs.size > 1) fail("G143", `${CODES.G143.what} (x${factor})`);
    return;
  }
  notes.push("no stem mutation loaded (the bounds the Grammar declares refuse x1.4 and x0.7): G141 to G143 were not judged");
}

/**
 * The most rows of a table the picture shows (a table tile, or a table element in a view), and whether an
 * interpolation check is shown.
 * @param {import("./drive.js").Leg} leg @param {Record<string, string>} marks
 */
function tableShown(leg, marks) {
  let rows = 0;
  let interpolation = false;
  for (const m of Object.values(marks)) {
    rows = Math.max(rows, (m.match(/<tr\b/g) ?? []).length - 1);
    if (/interpolat|compatib/i.test(m)) interpolation = true;
  }
  const frame = leg.opened.core.frame;
  for (const p of frame?.parts ?? []) {
    for (const tile of p.tiles ?? []) {
      if (/interpolat|compatib/i.test(`${tile.title ?? ""} ${JSON.stringify(tile.body)}`)) interpolation = true;
      for (const c of tile.body ?? []) if (c.kind === "table") rows = Math.max(rows, (c.rows ?? []).length);
    }
  }
  return { rows, interpolation };
}
