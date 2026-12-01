// The Lens Bench Kit trial's leg check. The leg folder holds one package folder and `workbench.js` (the glue). The
// package is loaded as the workbench page loads it (kit/core/load.js), its examples built and its manifest tests run;
// each of the two prescribed examples is played alone as a page preset (the host's loadPreset and createSession) and
// its `efl` and `bfl` outputs are compared with this checker's own paraxial trace of the published prescription; its
// views are run and read (a cross-section with Grips, a chart), its Grips dragged, its sensor param set and its
// Controls played on the page; the glass catalog is scaled in a copy of the package to see the runtime read it; then
// the glue is loaded, its page tree read and the glue played. The T2xx codes are the trial's own (codes.js); every K,
// S, H, N, U, W and LOAD error is the kit's or the host's.
//
// A checker in Node runs no element. A view here is a render function: it is called on what the page hands it, and
// the markup it returns is what is read (a chart's points and labels, what changed after an action). Whether the
// picture is the lens is read from a screenshot, by a person.

import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { readPackageDir, PackageDirError } from "../../pkg/dir.js";
import { checkExamples, textOf } from "../../../kit/package/index.js";
import { runTests } from "../../../kit/page/index.js";
import { moduleScope } from "../../../kit/define/index.js";
import { loadOnePackage, loadPreset, loadWorkbench } from "../../../kit/core/load.js";
import { loadRenders, renderViews } from "../../../kit/page/host/view-check.js";
import { fuzzWorkbench, formatFailure } from "../../../kit/page/host/view-fuzz.js";
import { ENV, drivenSession } from "./env.js";
import { t, fromHost, runDiagnostics, handed, drawn, packageFolders, manifestEntry, numberOutput, fmt } from "./reads.js";
import { trace, surfacesOf } from "./paraxial.js";
import { chartFacts, chartProblems } from "./chart.js";
import { forbiddenUses } from "./scan.js";
import { jsonFiles, mutated } from "./mutate.js";
import { dockOf } from "./dock.js";

/** @typedef {import("./reads.js").Diagnostic} Diagnostic */
/** @typedef {{ ok: boolean, diagnostics: Diagnostic[], notes: string[], measured: Record<string, unknown> }} CheckResult */

/** The leg folder is missing. */
export class CheckTargetError extends Error {}

/** How close a reported EFL or BFL must be to the checker's trace: a fraction of the traced EFL (0.5%). */
export const TOLERANCE = 0.005;
/** The fuzzer's seed, and by default how many interactions it sends each example and the glue. */
export const FUZZ = Object.freeze({ seed: 1, steps: 120 });
/** The param the task names for the imaging area's size. */
export const SENSOR = "sensor";
/** Frames a second on the checker's page. */
const FPS = 60;

/** The two prescribed examples: the manifest path the task names, and the harness's prescription file. */
export const PRESCRIBED = Object.freeze([
  { example: "examples/double-gauss.js", file: "double-gauss.json" },
  { example: "examples/sonnar.js", file: "sonnar.json" },
]);

const DATA = new URL("../data/", import.meta.url);
const readData = (/** @type {string} */ f) => JSON.parse(readFileSync(new URL(f, DATA), "utf8"));

/** The checker's reference EFL and BFL for a prescription file. @param {string} file */
export function reference(file) {
  return trace(surfacesOf(readData(file), readData("glasses.json").glasses));
}

/** Every glass code the two prescriptions use. */
const glassCodes = () => [...new Set(PRESCRIBED.flatMap(({ file }) => readData(file).surfaces.map((/** @type {any} */ s) => s.glass)).filter((/** @type {string} */ g) => g !== "air"))];


/**
 * Checks a leg folder.
 * @param {string} dir
 * @param {{ fuzzSteps?: number }} [options]  `fuzzSteps`: interactions the fuzzer sends each example and the glue (120)
 * @returns {Promise<CheckResult>}
 */
export async function checkLeg(dir, options = {}) {
  const steps = options.fuzzSteps ?? FUZZ.steps;
  if (!existsSync(dir)) throw new CheckTargetError(`${dir} does not exist`);
  /** @type {Diagnostic[]} */
  const out = [];
  /** @type {string[]} */
  const notes = [];
  /** @type {Record<string, unknown>} */
  const measured = {};
  const folders = packageFolders(dir);
  if (folders.length !== 1) {
    out.push(t("T200", `the folder holds ${folders.length} package folders, not one`, "hand in exactly one package folder (with its wb-package.json) beside workbench.js", "."));
    if (!folders.length) return done(out, notes, measured);
  }
  const label = folders[0];
  let files;
  try { files = readPackageDir(join(dir, label)); } catch (e) { if (e instanceof PackageDirError) throw new CheckTargetError(e.message); throw e; }
  const at = (/** @type {string} */ f) => `${label}/${f}`;
  const gluePath = join(dir, "workbench.js");
  const glue = existsSync(gluePath) ? readFileSync(gluePath, "utf8") : null;
  out.push(...usesOf(label, files, glue));
  const { pkg, diagnostics } = await loadOnePackage(label, files, ENV);
  out.push(...diagnostics.map((d) => fromHost(d, at("wb-package.json"), `${label}/`)));
  if (!pkg) return done(out, notes, measured);
  const loaded = pkg.loaded;
  /** @param {string} p */
  const importModule = (p) => ENV.importUrl(/** @type {string} */ (pkg.urls.get(p)));
  const buildOptions = (/** @type {string} */ p, /** @type {any} */ mod) => moduleScope(textOf(files[p]) ?? "", mod);
  const ex = await checkExamples(loaded, { importModule, buildOptions });
  out.push(...ex.map((d) => fromHost(d, at("wb-package.json"), `${label}/`)));
  if (!ex.length && (loaded.tests ?? []).length) {
    const tr = await runTests(loaded, { importModule, buildOptions });
    out.push(...tr.diagnostics.map((d) => fromHost(d, at("wb-package.json"), `${label}/`)));
  }
  const examples = loaded.examples ?? [];
  const uiFile = at(manifestEntry(files, "ui"));
  const ui = loaded.ui;
  const renderCount = Object.values(/** @type {Record<string, any>} */ (ui?.views ?? {})).filter((v) => typeof v.render === "string").length;
  if (renderCount < 2) out.push(t("T212", `the UI declares ${renderCount} render views; the task asks for a cross-section and a performance view, each its own`, 'declare both in your UI\'s views, each with render: "./<file>.js" (docs/kit/API.md, "Views")', uiFile));
  if (!Object.keys(ui?.grips ?? {}).length) out.push(t("T213", "the UI declares no Grip, so a person cannot drag a radius in the view", "declare a Grip in your UI's grips whose target is a surface's radius (docs/kit/API.md, defineUI)", uiFile));
  out.push(...catalogFile(label, files));
  /** @type {Record<string, { efl?: number, bfl?: number, chart: string | null }>} */
  const seen = {};
  if (!ex.length) {
    for (const { example, file } of PRESCRIBED) {
      if (!examples.includes(example)) { out.push(t("T201", `the manifest's examples do not list ${example}`, `write ${example} from prescriptions/${file} and list it in "examples"`, at("wb-package.json"))); continue; }
      const played = await playExample(label, files, example, file, steps, notes, measured);
      out.push(...played.out);
      seen[example] = played.seen;
    }
    const first = seen[PRESCRIBED[0].example];
    if (first?.efl !== undefined && first.bfl !== undefined) out.push(...(await catalogRead(label, files, PRESCRIBED[0].example, first, notes)));
    const [a, b] = PRESCRIBED.map((p) => seen[p.example]?.chart);
    if (a && b && a === b) out.push(t("T223", "the two lenses' performance charts are the same markup", "compute the chart's data in the runtime from the lens's trace, so each lens has its own", at("wb-package.json")));
  }
  out.push(...(await playGlue(label, files, glue, steps, notes, measured)));
  return done(out, notes, measured);
}

/**
 * T221 for each network or Node use in the package's modules and the glue.
 * @param {string} label @param {Record<string, string | Uint8Array>} files @param {string | null} glue @returns {Diagnostic[]}
 */
function usesOf(label, files, glue) {
  /** @type {Record<string, string>} */
  const texts = {};
  for (const [p, c] of Object.entries(files)) if (p.endsWith(".js")) texts[`${label}/${p}`] = textOf(c) ?? "";
  if (glue !== null) texts["workbench.js"] = glue;
  return forbiddenUses(texts).map((u) => ({ ...t("T221", `${u.what}: ${u.kind === "network" ? "a workbench loads nothing from the network" : "a package runs in the page, where no Node built-in exists"}`, "remove it: the data a package needs is its own files, read by the runtime (docs/kit/API.md, \"Data files\")", u.file), line: u.line }));
}

/**
 * T210 unless a JSON file of the package holds every glass code the two prescriptions use.
 * @param {string} label @param {Record<string, string | Uint8Array>} files @returns {Diagnostic[]}
 */
function catalogFile(label, files) {
  const codes = glassCodes();
  const holds = jsonFiles(files).some((p) => { const text = textOf(files[p]) ?? ""; return codes.every((c) => text.includes(c)); });
  return holds ? [] : [t("T210", `no JSON data file in the package holds the glass codes the prescriptions use (${codes.slice(0, 3).join(", ")}, …)`, "put the glass catalog in a JSON file of the package, name it in your Dialect's files, and read it in the runtime as ctx.files.<name> (docs/kit/API.md, \"Data files\")", `${label}/wb-package.json`)];
}

/**
 * The mutation check: the first example on a copy of the package whose JSON files hold scaled numbers. A runtime that
 * reads its catalog from the data file gives another EFL or BFL for it (or fails to run); one with a table of its own
 * gives the same.
 * @param {string} label @param {Record<string, string | Uint8Array>} files @param {string} example @param {{ efl?: number, bfl?: number }} base @param {string[]} notes
 * @returns {Promise<Diagnostic[]>}
 */
async function catalogRead(label, files, example, base, notes) {
  if (!jsonFiles(files).length) return [];
  const copy = await mutated(files);
  const loaded = await loadPreset({ packages: { [label]: copy }, package: JSON.parse(textOf(files["wb-package.json"]) ?? "{}").name, example }, ENV);
  const part = loaded.composed?.parts.find((/** @type {any} */ p) => p.name !== "page")?.name;
  if (!loaded.composed || part === undefined) { notes.push("catalog: the package did not run on scaled data files, so the runtime reads them"); return []; }
  const { session, frames } = drivenSession(loaded);
  frames(FPS);
  const efl = numberOutput(session.page.run, part, "efl").value, bfl = numberOutput(session.page.run, part, "bfl").value;
  session.stop();
  const differs = (/** @type {number | undefined} */ a, /** @type {number | undefined} */ b) => a === undefined || b === undefined || Math.abs(a - b) > 1e-9 * Math.max(1, Math.abs(b));
  notes.push(`catalog: scaling the data files' numbers moved efl ${fmt(base.efl)} to ${fmt(efl)} and bfl ${fmt(base.bfl)} to ${fmt(bfl)}`);
  if (differs(efl, base.efl) || differs(bfl, base.bfl)) return [];
  return [t("T211", "scaling every number in the package's JSON data files changed neither efl nor bfl: the runtime's glass table is not the data file", "read each glass's index from ctx.files.<name>, as the Dialect's files entry names it, and keep no copy of the table in a module (docs/kit/API.md, \"Data files\")", `${label}/wb-package.json`)];
}

/**
 * The Controls the page lists, each on a fresh session: its record moved away from the start. "Changed" is against a
 * page nobody played, at the same instant: what a view is handed holds the part's whole state, which may change by
 * itself (a clock, a counter).
 * @param {any} c
 */
function recordFor(c) {
  const d = c.decl ?? {};
  switch (c.kind) {
    case "number": { const far = Math.abs(d.max - d.value) >= Math.abs(d.value - d.min) ? d.max : d.min; return { value: d.value + 0.75 * (far - d.value) }; }
    case "toggle": return { value: !d.value };
    case "choice": { const other = (d.options ?? []).find((/** @type {string} */ o) => o !== d.value); return other === undefined ? null : { value: other }; }
    case "vector": return { value: d.max === undefined ? null : Array.from({ length: d.dims }, () => d.max) };
    case "buttons": return Object.fromEntries((d.buttons ?? []).map((/** @type {string} */ b, /** @type {number} */ i) => [b, i === 0]));
    default: return null;
  }
}

/**
 * One prescribed example played alone, as the page plays a package's example (a preset): its outputs against the
 * trace, its views (the chart read), its Grips dragged, its sensor param set, its Controls played, and the fuzzer.
 * @param {string} label @param {Record<string, string | Uint8Array>} files @param {string} example @param {string} file @param {number} steps
 * @param {string[]} notes @param {Record<string, unknown>} measured
 * @returns {Promise<{ out: Diagnostic[], seen: { efl?: number, bfl?: number, chart: string | null } }>}
 */
async function playExample(label, files, example, file, steps, notes, measured) {
  /** @type {Diagnostic[]} */
  const out = [];
  const where = `${label}/${example}`;
  /** @type {{ efl?: number, bfl?: number, chart: string | null }} */
  const seen = { chart: null };
  const loaded = await loadPreset({ packages: { [label]: files }, package: JSON.parse(textOf(files["wb-package.json"]) ?? "{}").name, example }, ENV);
  out.push(...loaded.diagnostics.map((d) => fromHost(d, where, `${label}/`)));
  if (!loaded.composed) return { out, seen };
  const { renders } = await loadRenders(loaded, ENV.importUrl);
  const part = /** @type {string} */ (loaded.composed.parts.find((/** @type {any} */ p) => p.name !== "page")?.name);
  const views = renderViews(loaded).filter((v) => v.part === part);
  const { session, frames } = drivenSession(loaded);
  const pg = session.page;
  frames(FPS);
  const ref = reference(file);
  /** @type {Record<string, unknown>} */
  const m = { reference: ref };
  measured[example] = m;
  for (const [name, refValue, code] of /** @type {[string, number, string][]} */ ([["efl", ref.efl, "T203"], ["bfl", ref.bfl, "T204"]])) {
    const got = numberOutput(pg.run, part, name);
    if (got.problem !== undefined) { out.push(t("T202", `${example}: no number from the value output ${name}: ${got.problem}`, `offer ${name}, in millimeters, as a value output of your Dialect`, where)); continue; }
    m[name] = got.value;
    seen[/** @type {"efl" | "bfl"} */ (name)] = got.value;
    if (Math.abs(/** @type {number} */ (got.value) - refValue) > TOLERANCE * ref.efl) out.push(t(code, `${example}: ${name} is ${got.value.toFixed(3)} mm; a paraxial trace of the prescription gives ${refValue.toFixed(3)} mm (tolerance ±${(TOLERANCE * ref.efl).toFixed(2)} mm)`, `check the example against prescriptions/${file}, and your trace's ${name}`, where));
  }
  const now = handed(session, part);
  const pictures = drawn(session, views, renders);
  // the cross-section is a view a Grip is handed in; the chart is the view besides it that draws the most points
  const sections = new Set(now.grips.map((/** @type {any} */ g) => g.view));
  const candidates = views.filter((v) => !sections.has(v.view) && Object.hasOwn(pictures, v.view)).map((v) => ({ view: v.view, markup: pictures[v.view], facts: chartFacts(pictures[v.view]) }));
  const chart = candidates.sort((a, b) => (b.facts?.points ?? -1) - (a.facts?.points ?? -1))[0];
  m.views = views.map((v) => v.view);
  if (!chart) out.push(t("T215", `${example}: no view besides the cross-section to hold the chart (views: ${views.map((v) => v.view).join(", ") || "none"}; the cross-section is the view a Grip is handed in)`, "declare a second render view that draws the chart as an svg, with no Grip in it", where));
  else {
    seen.chart = chart.markup;
    const problem = chartProblems(chart.facts);
    if (problem.points) out.push(t("T215", `${example}: the view '${chart.view}' is no x/y chart: ${problem.points}`, "draw the chart as an svg with a polyline or path (or circles) of the computed points (docs/kit/API.md, \"Views\")", where));
    else if (problem.axes) out.push(t("T216", `${example}: the chart in '${chart.view}' has ${problem.axes}`, "draw both axes as lines and label them with text elements: a title for each, and tick values", where));
    m.chart = { view: chart.view, ...chart.facts };
  }
  const grips = pg.grips().filter((/** @type {any} */ g) => g.part === part);
  m.grips = grips.map((/** @type {any} */ g) => `${g.grip}#${g.index} ${g.kind} → ${g.to}${g.disabled ? ` (disabled: ${g.disabled.code})` : ""}`);
  const enabled = now.grips.filter((/** @type {any} */ g) => !g.disabled);
  const unplayed = baseline(loaded, part, views, renders, chart?.view);
  /** @type {boolean[]} */
  const chartMoved = [];
  if (!grips.length) { /* T213 is said once, at the UI */ }
  else if (!enabled.length) out.push(t("T213", `${example}: no view is handed an enabled Grip (${grips.length} declared for this lens, ${now.grips.length} in a view's frame)`, "give the view the frame the Grips' points are in, and give each surface a Grip whose target is its radius as the Program writes it (a literal)", where));
  else {
    const moved = dragViewUntilChange(loaded, enabled, part, views, renders, chart?.view);
    m.drag = moved;
    chartMoved.push(!!moved.chartChanged && moved.chart !== unplayed.chart);
    if (!moved.changed) out.push(t("T214", `${example}: dragging each Grip in its view (wb-grip) changed neither the EFL nor what the views are handed`, "target a surface's radius with the Grip, and trace the lens again when it changes", where));
  }
  out.push(...sensorProblems(loaded, part, example, where, unplayed.text, m));
  const played = playControls(loaded, part, unplayed, views, renders, chart?.view);
  m.controls = played;
  chartMoved.push(...played.map((c) => c.chartChanged));
  if (!played.some((c) => c.changed)) out.push(t("T220", `${example}: ${played.length ? "no Control" : "no Control declared; none"} changed what the views are handed when played`, "declare a Control (the aperture, say) and trace the lens again when it is played (docs/kit/API.md, defineUI, \"Controls\")", where));
  if (chart && !chartMoved.some(Boolean)) out.push(t("T217", `${example}: the chart in '${chart.view}' is the same markup after a Grip drag and after each Control was played`, "compute the chart's data in the runtime from the lens's trace, so it follows a radius and the aperture", where));
  out.push(...runDiagnostics(pg, where));
  session.stop();
  out.push(...(await fuzz(loaded, renders, where, example, steps, notes, m)));
  const drag = /** @type {any} */ (m.drag);
  notes.push(`${example}: efl ${fmt(m.efl)} (trace ${ref.efl.toFixed(3)}), bfl ${fmt(m.bfl)} (trace ${ref.bfl.toFixed(3)}), chart ${chart ? `in '${chart.view}' (${chart.facts?.points ?? 0} points, ${chart.facts?.axes ?? 0} axis elements, ${chart.facts?.labels ?? 0} labels)` : "none"}, ${grips.length} Grips${drag?.changed ? ` (dragging ${drag.grip} wrote ${drag.to} = ${drag.value}, efl ${fmt(drag.efl[0])} → ${fmt(drag.efl[1])})` : ""}, sensor ${JSON.stringify(m.sensor ?? null)}, controls ${played.map((c) => `${c.name}${c.changed ? " (changed what the views are handed)" : ""}`).join(", ") || "none"}`);
  return { out, seen };
}

/**
 * What a page nobody played holds at the instant the played ones are read (two seconds in): the views' handed text
 * and the chart's markup.
 * @param {any} loaded @param {string} part @param {any[]} views @param {Record<string, (snapshot: any) => unknown>} renders @param {string | undefined} chartView
 */
function baseline(loaded, part, views, renders, chartView) {
  const { session, frames } = drivenSession(loaded);
  frames(2 * FPS);
  const text = handed(session, part).text;
  const chart = chartView === undefined ? null : (drawn(session, views, renders)[chartView] ?? null);
  session.stop();
  return { text, chart };
}

/**
 * The sensor param: declared by the Program, and changing it must change the EFL or what the views are handed (the
 * state, reads and Grips: a view's echo of the param itself does not count).
 * @param {any} loaded @param {string} part @param {string} example @param {string} where @param {string} unplayedText @param {Record<string, unknown>} m
 * @returns {Diagnostic[]}
 */
function sensorProblems(loaded, part, example, where, unplayedText, m) {
  const { session, frames } = drivenSession(loaded);
  try {
    frames(FPS);
    const params = session.page.run.params(part);
    if (!Object.hasOwn(params, SENSOR)) return [t("T218", `${example}: the Program declares no param named '${SENSOR}'`, `declare the imaging area's size as a param named ${SENSOR} (its diagonal in millimeters) in your Grammar and in each example`, where)];
    const range = session.viewSnapshot(part, renderViewName(loaded, part))?.ranges?.[SENSOR];
    const now = Number(params[SENSOR]);
    const target = range ? now + 0.7 * ((Math.abs(range.max - now) >= Math.abs(now - range.min) ? range.max : range.min) - now) : now * 1.5;
    const refused = session.setParam(part, SENSOR, target);
    frames(FPS);
    const changed = handed(session, part).text !== unplayedText;
    m.sensor = { from: now, to: target, changed, ...(refused.length ? { refused: refused.map((/** @type {any} */ r) => r.code) } : {}) };
    return changed ? [] : [t("T219", `${example}: setting ${SENSOR} from ${now} to ${target} changed neither the EFL nor what the views are handed${refused.length ? ` (refused: ${refused.map((/** @type {any} */ r) => r.code).join(" ")})` : ""}`, "use the param in the runtime: the field of the off-axis rays follows the imaging area's size", where)];
  } finally { session.stop(); }
}

/** A view of the part to read the params' ranges from. @param {any} loaded @param {string} part */
const renderViewName = (loaded, part) => renderViews(loaded).find((v) => v.part === part)?.view ?? "";

/**
 * Drags enabled Grips as a view does, each on a fresh session, until one changes the EFL or what the views are handed:
 * wb-grip events in the view's frame, a fortieth of the frame's extent each way (a preview at the Grip's point, two
 * moves, a commit).
 * @param {any} loaded @param {any[]} grips  from `handed` @param {string} part @param {any[]} views @param {Record<string, (snapshot: any) => unknown>} renders @param {string | undefined} chartView
 * @returns {{ changed: boolean, chartChanged?: boolean, chart?: string | null, grip?: string, view?: string, to?: string, value?: unknown, efl?: Array<number | undefined> }}
 */
function dragViewUntilChange(loaded, grips, part, views, renders, chartView) {
  const tries = [[1, 0], [-1, 0], [0, 1], [0, -1]];
  for (const g of grips) {
    for (const [fx, fy] of tries) {
      const { session, frames, commits } = drivenSession(loaded);
      try {
        frames(FPS);
        const fresh = handed(session, part).grips.find((/** @type {any} */ x) => x.view === g.view && x.id === g.id && x.index === g.index);
        if (!fresh || fresh.disabled) continue;
        const dx = fx * (fresh.extent.max[0] - fresh.extent.min[0]) / 40, dy = fy * (fresh.extent.max[1] - fresh.extent.min[1]) / 40;
        const chartOf = () => (chartView === undefined ? null : (drawn(session, views, renders)[chartView] ?? null));
        const before = { efl: numberOutput(session.page.run, part, "efl").value, text: handed(session, part).text, chart: chartOf() };
        /** @param {number} share @param {"preview" | "commit"} phase */
        const send = (share, phase) => session.viewEvent(part, "wb-grip", { grip: fresh.id, index: fresh.index, at: [fresh.at[0] + dx * share, fresh.at[1] + dy * share], phase });
        if (send(0, "preview").length) continue;
        send(0.5, "preview"); frames(2);
        send(1, "preview"); frames(2);
        send(1, "commit");
        frames(FPS / 2);
        const after = { efl: numberOutput(session.page.run, part, "efl").value, text: handed(session, part).text, chart: chartOf() };
        const commit = commits.at(-1) ?? {};
        if (after.efl !== before.efl || after.text !== before.text) return { changed: true, chartChanged: after.chart !== before.chart, chart: after.chart, grip: `${g.id}#${g.index}`, view: g.view, to: commit.to, value: commit.value, efl: [before.efl, after.efl] };
      } finally { session.stop(); }
    }
  }
  return { changed: false };
}

/**
 * Plays each Control the page lists, each on a fresh session: its record moved away from the start.
 * @param {any} loaded @param {string} part @param {{ text: string, chart: string | null }} unplayed @param {any[]} views @param {Record<string, (snapshot: any) => unknown>} renders @param {string | undefined} chartView
 * @returns {Array<{ name: string, kind: string, changed: boolean, chartChanged: boolean, skipped?: string }>}
 */
function playControls(loaded, part, unplayed, views, renders, chartView) {
  const probe = drivenSession(loaded);
  const list = probe.session.page.controls();
  probe.session.stop();
  return list.map((/** @type {any} */ c) => {
    const record = recordFor(c);
    if (!record) return { name: c.name, kind: c.kind, changed: false, chartChanged: false, skipped: "a kind the checker does not play" };
    const { session, frames } = drivenSession(loaded);
    frames(FPS);
    const refused = session.control(c.name, record, c.to ? { phase: "preview" } : {});
    frames(FPS);
    const changed = handed(session, part).text !== unplayed.text;
    const chartChanged = chartView !== undefined && (drawn(session, views, renders)[chartView] ?? null) !== unplayed.chart;
    session.stop();
    return { name: c.name, kind: c.kind, changed, chartChanged, ...(refused.length ? { skipped: refused.map((/** @type {any} */ r) => r.code).join(" ") } : {}) };
  });
}

/**
 * The kit's generated fuzzer over a loaded workbench's declared Controls, params and Grips (T222, with the seed and
 * the shortest prefix that reproduces the failure). The render check on the first frames ran when it loaded.
 * @param {any} loaded @param {Record<string, (snapshot: any) => unknown>} renders @param {string} where @param {string} what @param {number} steps @param {string[]} notes @param {Record<string, unknown>} m
 * @returns {Promise<Diagnostic[]>}
 */
async function fuzz(loaded, renders, where, what, steps, notes, m) {
  if (steps <= 0) return [];
  const r = fuzzWorkbench(loaded, { seed: FUZZ.seed, steps, renders });
  notes.push(`${what}: fuzzed ${r.interactions.length} interactions (seed ${FUZZ.seed}), ${r.checked.renders} renders checked${r.skipped.length ? `; not fuzzed: ${r.skipped.join("; ")}` : ""}`);
  m.fuzz = { seed: FUZZ.seed, interactions: r.interactions.length, renders: r.checked.renders, skipped: r.skipped, failure: r.failure ? { code: r.failure.code, message: r.failure.message, at: r.failure.at } : null };
  return r.failure ? [t("T222", `${what}: ${formatFailure(r)}`, "make the page hold for every interaction its declarations allow: guard what a render reads (a list that may be empty, a value at its range's edge, text with < or & in it), and keep the step total", where)] : [];
}

/**
 * The glue: workbench.js loaded with the package as the page loads a workbench, its page tree read, then played.
 * @param {string} label @param {Record<string, string | Uint8Array>} files @param {string | null} glue @param {number} steps @param {string[]} notes @param {Record<string, unknown>} measured
 * @returns {Promise<Diagnostic[]>}
 */
async function playGlue(label, files, glue, steps, notes, measured) {
  if (glue === null) return [t("T205", "there is no workbench.js", "write the glue as workbench.js in your folder, beside the package", "workbench.js")];
  /** @type {Diagnostic[]} */
  const out = [];
  const w = await loadWorkbench({ packages: { [label]: files }, glue: { path: "workbench.js", text: glue } }, ENV);
  out.push(...w.diagnostics.map((d) => fromHost(d, "workbench.js")));
  if (!w.composed) { if (!out.some((d) => d.severity === "error")) out.push(t("T205", "the glue did not build", "see the diagnostics above", "workbench.js")); return out; }
  const pkg = w.packages[0];
  const parts = w.composed.parts.filter((/** @type {any} */ p) => p.dialect === pkg?.name);
  if (!parts.length) out.push(t("T206", `no part of the glue is a ${pkg?.name}`, "add a part of your package with .part(<builder>)", "workbench.js"));
  const names = new Set(parts.map((/** @type {any} */ p) => /** @type {string} */ (p.name)));
  const views = pkg?.loaded?.ui?.views ?? {};
  const dock = dockOf(w.composed.layout ?? null, names, (_part, view) => typeof views[view]?.panel === "string");
  if (parts.length) {
    if (dock.tabsOfViews < 2) out.push(t("T207", `the glue's page tree has no tabs holding two views of ${pkg?.name} (the most in one: ${dock.tabsOfViews})`, "put the cross-section and the performance view in one { tabs: [<part>.view.<view>, <part>.view.<view>] } (docs/kit/workbench/README.md, \"The page tree\")", "workbench.js"));
    if (!dock.split) out.push(t("T208", "the glue's page tree has no split", "dock the tabs beside another cell: { dir: \"row\", items: [{ share: <n>, cell: … }, …] } (docs/kit/workbench/README.md, \"The page tree\")", "workbench.js"));
    if (!dock.controls) out.push(t("T209", "the glue's page tree places no Controls panel", 'place the generated "controls" view, or a panel view of your package, in the tree (docs/kit/workbench/README.md, "The page tree")', "workbench.js"));
  }
  const { renders } = await loadRenders(w, ENV.importUrl);
  const { session, frames } = drivenSession(w);
  frames(2 * FPS);
  measured.glue = { parts: [...names], tree: dock };
  notes.push(`workbench.js: parts ${[...names].join(", ") || "none"}, tabs of ${dock.tabsOfViews} views, split ${dock.split}, Controls panel ${dock.controls}`);
  out.push(...runDiagnostics(session.page, "workbench.js"));
  session.stop();
  out.push(...(await fuzz(w, renders, "workbench.js", "workbench.js", steps, notes, /** @type {any} */ (measured.glue))));
  return out;
}

/** @param {Diagnostic[]} out @param {string[]} notes @param {Record<string, unknown>} measured @returns {CheckResult} */
const done = (out, notes, measured) => ({ ok: !out.some((d) => d.severity === "error"), diagnostics: out, notes, measured });
