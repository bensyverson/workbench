// A leg's check for task P or G: the order of the checks. The shared pieces are scripts/playground-trial/checker's
// (the page in Node, loading a leg folder); the codes here (ST...) are this trial's, every K, S, H, N, L, U, W and LOAD
// diagnostic is the kit's or the host's.
//
// (T100, from the shared loader: no package folder or workbench.js); ST110 the network or a Node built-in; ST120 (R1) text read in trusted
// JavaScript; ST121 (R2) the answer's slot is not in the CPU tier; ST130 a Control or value output missing or mistyped;
// ST140 to ST143 task P's answers; ST150 to ST152 task P's deep inputs; ST151 a trap on an ordinary input; ST160 (R3)
// no arena; ST170, ST171 task G's words and widths; ST172 (R7) a table that is not read from the data file; ST180 REPORT.md.

import { loadLeg, packageFolders, fromHost, t, CheckTargetError } from "../../playground-trial/checker/load.js";
import { jsFiles, scanFiles, blank } from "./scan.js";
import { openRun } from "./play.js";
import { checkRows, checkDeep } from "./phases-p.js";
import { checkTexts, withOtherTable, shippedTable } from "./phases-g.js";
import { checkReport } from "./report.js";
import { TASKS } from "./spec.js";

export { CheckTargetError };

/** @typedef {import("../../playground-trial/checker/load.js").Diagnostic} Diagnostic */
/** @typedef {{ ok: boolean, diagnostics: Diagnostic[], notes: string[] }} CheckResult */

/** The phases, in the order they run. `static` and `load` run whenever the others do. */
export const PHASES = Object.freeze(["static", "load", "behavior", "deep", "table", "report"]);

/**
 * @param {string} dir @param {"p" | "g"} task @param {{ phases?: readonly string[] }} [options]
 * @returns {Promise<CheckResult>}
 */
export async function checkLeg(dir, task, options = {}) {
  const phases = new Set(options.phases ?? PHASES);
  const spec = TASKS[task];
  /** @type {Diagnostic[]} */
  const out = [];
  /** @type {string[]} */
  const notes = [];
  const done = () => ({ ok: !out.some((d) => d.severity === "error"), diagnostics: out, notes });
  const finish = () => { if (phases.has("report")) out.push(...checkReport(dir)); return done(); };
  packageFolders(dir);

  // static: the environment, R1, R2, R3
  const files = jsFiles(dir);
  const scan = scanFiles(files);
  for (const h of scan.environment) out.push({ ...t("ST110", `${h.file} reaches for ${h.what}`, "a leg's code runs in the browser page: no network, no Node built-in, no dynamic import", h.file), line: h.line });
  for (const h of scan.text) out.push({ ...t("ST120", `R1: ${h.file} reads text with ${h.what}`, "trusted JavaScript may pass a string to the kernel and keep what it returns; reading, searching or slicing a string belongs in the CPU-tier lambda: <s>.utf16Codes() and fromUtf16Codes(...)", h.file), line: h.line });
  const dialects = files.filter((f) => f.role === "dialect");
  if (dialects.length > 0 && !dialects.some((f) => /^[^/\n]*\btier\s*:\s*["']cpu["']/m.test(f.text))) out.push(t("ST121", `R2: no slot of the Dialect declares tier: "cpu", so the ${spec.slot} lambda cannot read text`, `the ${spec.slot} slot keeps tier: "cpu"`, dialects[0].file));
  if (task === "p" && files.some((f) => f.file === "workbench.js")) {
    const program = blank(files.find((f) => f.file === "workbench.js")?.text ?? "");
    if (!/\.push\(\s*\{/.test(program)) out.push(t("ST160", "R3: the Program pushes no record onto a list, so there is no arena of nodes", "the AST is one list of records with a tag and child indices: <nodes>.push({ <tag>: …, <child>: … })"));
    else if (/\.push\(\s*\[/.test(program) || /\bnew\s+Map\b/.test(program)) out.push(t("ST160", "R3/R4: the Program pushes a list onto a list, or makes a Map", "keep one list of records; children are indices into it; a table keyed by number is a list"));
  }
  if (!phases.has("load")) return finish();

  const { loaded, diagnostics } = await loadLeg(dir);
  out.push(...diagnostics);
  if (!loaded?.composed) return finish();
  const probe = openRun(loaded, task);
  if (probe.problem) { out.push(t("ST130", probe.problem, `declare a text Control named ${spec.control} in the package's UI, as the scaffold does: the page plays it with no wire`, "workbench.js")); return finish(); }
  const stopped = probe.stopped();
  if (stopped) { out.push(t("ST151", `the part stopped as it started: ${stopped.code} ${stopped.message}`, "its first run, on the starting text, must complete: a loop that never ends, or a recursion past the call budget, traps (N015)")); return finish(); }
  const have = probe.read();
  const bad = Object.entries(spec.outputs).filter(([name, type]) => typeof have[name] !== type);
  for (const [name, type] of bad) out.push(t("ST130", `the value output ${name} is missing or is not a ${type} (it reads ${JSON.stringify(have[name])})`, "keep the scaffold's ports and runtime: the checker reads these outputs"));
  if (bad.length > 0) return finish();

  if (task === "p") {
    if (phases.has("behavior")) { const r = checkRows(loaded); out.push(...r.diagnostics); notes.push(...r.notes); notes.push(`checked ${r.count} sources`); }
    if (phases.has("deep")) { const r = checkDeep(loaded); out.push(...r.diagnostics); notes.push(...r.notes); }
  } else {
    const table = shippedTable(dir);
    if (!table) out.push(t("ST172", "R7: no JSON data file in a package folder holds { advances: [128 numbers], fallback: number }", "keep the advance table in its data file and read it through ctx.files in the runtime"));
    else {
      if (phases.has("behavior")) { const r = checkTexts(loaded, table.advances, table.fallback, ""); out.push(...r.diagnostics); notes.push(...r.notes); }
      if (phases.has("table")) {
        const other = await withOtherTable(dir);
        if ("problem" in other) out.push(t("ST172", `R7: ${other.problem}`, "keep the advance table in its data file"));
        else if (!other.loaded?.composed) out.push(...other.diagnostics.map((d) => ({ ...d, message: `with another table in the data file: ${d.message}` })), t("ST172", "R7: the workbench did not build with another advance table in the data file", "the kit's messages above say why"));
        else { const r = checkTexts(other.loaded, other.advances, other.fallback, "with another advance table in the data file: "); for (const d of r.diagnostics) out.push(d.code === "ST171" ? { ...d, code: "ST172", fix: "R7: widths come from the advance table in the data file only; do not copy numbers into the lambda or the runtime" } : d); notes.push(...r.notes); }
      }
    }
  }
  for (const d of [...probe.session.page.diagnostics]) if (d.severity === "error" && !out.some((x) => x.message === d.message)) out.push(fromHost(d, "workbench.js"));
  return finish();
}
