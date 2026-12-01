// The Language Design Playground trial's leg check. A leg folder holds a package folder (or more), workbench.js and
// REPORT.md. The workbench is loaded as the page loads it (kit/core/load.js) and played through kit/page/host's own
// session: texts are sent through the page's text Controls as the page sends them, and the value outputs and the views
// are read. The T codes are the trial's own; every K, S, H, N, U, W and LOAD diagnostic is the kit's or the host's.
// Checks that name a kit gap (spec.js GAPS) may be met or reported under Kit gaps in REPORT.md.

import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { spawn } from "node:child_process";
import { loadLeg, openPlay, packageFolders, fromHost, t, CheckTargetError } from "./load.js";
import { checkOutputs, checkDefaults, checkTable, checkGrammars, checkViews, capacityGap } from "./phases.js";
import { checkReport, reports } from "./report.js";
import { GAPS } from "./spec.js";

export { CheckTargetError };

/** @typedef {import("./load.js").Diagnostic} Diagnostic */
/** @typedef {{ ok: boolean, diagnostics: Diagnostic[], notes: string[], measured: Record<string, unknown> }} CheckResult */

/** The phases, in the order they run. `static` and `load` run whenever the others do. */
export const PHASES = Object.freeze(["static", "load", "table", "grammars", "views", "pathological", "report"]);

/** The most a case of the pathological inputs may take, in milliseconds. */
export const BUDGET_MS = Number(process.env.PLAYGROUND_PATHOLOGICAL_MS ?? 3000);

/** What a leg's own code may not reach for: the network, a Node built-in, a dynamic import. */
/** @type {Array<[RegExp, string]>} */
const FORBIDDEN = [
  [/\bfrom\s+["']node:/, "a Node built-in (node:)"],
  [/\bfrom\s+["'](fs|path|os|child_process|http|https|net|tls|dgram|crypto|worker_threads|vm|zlib|stream|url)["']/, "a Node built-in"],
  [/\brequire\s*\(/, "require"],
  [/\bimport\s*\(/, "a dynamic import"],
  [/\bfetch\s*\(/, "fetch (the network)"],
  [/\bXMLHttpRequest\b|\bWebSocket\b|\bEventSource\b|\bsendBeacon\b|\bimportScripts\b/, "the network"],
  [/\bprocess\.(env|argv|exit|stdout|cwd)\b/, "process (Node's)"],
];

/** Every .js file of the leg's package folders and workbench.js, with its text. @param {string} dir @returns {Array<{ file: string, text: string }>} */
function jsFiles(dir) {
  /** @type {Array<{ file: string, text: string }>} */
  const found = [{ file: "workbench.js", text: tryRead(join(dir, "workbench.js")) }];
  /** @param {string} rel */
  const walk = (rel) => {
    for (const e of readdirSync(join(dir, rel), { withFileTypes: true })) {
      if (e.name.startsWith(".")) continue;
      const p = `${rel}/${e.name}`;
      if (e.isDirectory()) walk(p);
      else if (e.name.endsWith(".js")) found.push({ file: p.slice(1), text: tryRead(join(dir, p)) });
    }
  };
  for (const l of packageFolders(dir)) walk(`/${l}`);
  return found;
}
const tryRead = (/** @type {string} */ p) => { try { return readFileSync(p, "utf8"); } catch { return ""; } };

/** The static scan: T110. @param {string} dir @returns {Diagnostic[]} */
function scanStatic(dir) {
  /** @type {Diagnostic[]} */
  const out = [];
  for (const { file, text } of jsFiles(dir)) {
    text.split("\n").forEach((line, i) => {
      if (/^\s*\/\//.test(line)) return;
      for (const [re, what] of FORBIDDEN) if (re.test(line)) out.push({ ...t("T110", `${file} reaches for ${what}`, "a leg's code runs in the browser page: no network, no Node built-in, no dynamic import", file), line: i + 1 });
    });
  }
  return out;
}

/**
 * The pathological inputs in a child process, killed when a case outlasts its budget.
 * @param {string} dir @param {number} budgetMs @returns {Promise<Diagnostic[]>}
 */
function pathological(dir, budgetMs) {
  return new Promise((resolve) => {
    /** @type {Diagnostic[]} */
    const out = [];
    const child = spawn(process.execPath, [new URL("./pathological.js", import.meta.url).pathname, dir], { stdio: ["ignore", "pipe", "ignore"] });
    /** @type {string | null} */
    let running = null;
    let buffer = "";
    let timer = setTimeout(() => kill("loading"), 30000);
    /** @param {string} what */
    function kill(what) {
      child.kill("SIGKILL");
      out.push(t("T170", `the input "${what}" had not been answered ${what === "loading" ? "30" : budgetMs / 1000} seconds after it was sent, and the checker stopped it`, "a parser must not hang on a grammar or an input: memoize, or bound the work, and report an error when it runs out"));
    }
    child.stdout.on("data", (chunk) => {
      buffer += chunk;
      for (let nl = buffer.indexOf("\n"); nl !== -1; nl = buffer.indexOf("\n")) {
        const line = buffer.slice(0, nl);
        buffer = buffer.slice(nl + 1);
        /** @type {any} */
        let m;
        try { m = JSON.parse(line); } catch { continue; }
        clearTimeout(timer);
        if (m.failed) out.push(t("T172", `the pathological inputs could not be played: ${m.failed}`, "fix what the other checks say first"));
        if (m.start) { running = m.start; timer = setTimeout(() => kill(m.start), budgetMs + 500); }
        if (m.done) {
          running = null;
          if (m.problem) out.push(t("T172", `${m.done}: ${m.problem}`, "a big or odd input must still parse (or fail with an error) and leave the part running"));
          if (m.ms > budgetMs) out.push(t("T171", `${m.done} took ${m.ms} ms, over the budget of ${budgetMs} ms`, "a parser's work must stay about linear in the source: memoize rule results at each position"));
        }
        if (m.loaded) timer = setTimeout(() => kill("loading"), 30000);
      }
    });
    child.on("close", () => { clearTimeout(timer); void running; resolve(out); });
  });
}

/**
 * @param {string} dir @param {{ phases?: readonly string[], budgetMs?: number }} [options]
 * @returns {Promise<CheckResult>}
 */
export async function checkLeg(dir, options = {}) {
  const phases = new Set(options.phases ?? PHASES);
  /** @type {Diagnostic[]} */
  const out = [];
  /** @type {string[]} */
  const notes = [];
  /** @type {Record<string, unknown>} */
  const measured = {};
  const done = () => ({ ok: !out.some((d) => d.severity === "error"), diagnostics: out, notes, measured });
  packageFolders(dir);
  out.push(...scanStatic(dir));
  const { loaded, diagnostics } = await loadLeg(dir);
  out.push(...diagnostics);
  if (!loaded?.composed) return phases.has("report") ? withReport(dir, out, notes, measured, [], done) : done();
  const play = openPlay(loaded);
  if (play.problem) {
    out.push(t("T120", play.problem, "declare the Control in your UI (kind: \"text\"), named by an Event input of its name, and wire it from the page in workbench.js", "workbench.js"));
    return phases.has("report") ? withReport(dir, out, notes, measured, [], done) : done();
  }
  measured.part = play.part;
  const outputs = checkOutputs(play);
  out.push(...outputs);
  if (outputs.length === 0) {
    const defaults = checkDefaults(play);
    out.push(...defaults);
    if (phases.has("table")) out.push(...checkTable(openPlay(loaded)));
    if (phases.has("grammars")) out.push(...checkGrammars(openPlay(loaded)));
  }
  /** @type {Array<{ id: string, unmet: string | null }>} */
  const gaps = [];
  if (phases.has("views") && outputs.length === 0) {
    const v = await checkViews(loaded, openPlay(loaded));
    out.push(...v.diagnostics);
    measured.views = v.shown;
    gaps.push({ id: "GAP-source-view", unmet: v.sourceInView ? null : "no render view's markup holds a textarea or input bound to the source Control" });
    gaps.push({ id: "GAP-capacity", unmet: capacityGap(openPlay(loaded)) });
  }
  const runErrors = openPlay(loaded);
  runErrors.frames(2);
  for (const d of [...runErrors.session.page.diagnostics, ...runErrors.session.page.run.diagnostics]) if (d.severity === "error") out.push(fromHost(d, "workbench.js"));
  if (phases.has("pathological") && outputs.length === 0) out.push(...(await pathological(dir, options.budgetMs ?? BUDGET_MS)));
  return phases.has("report") ? withReport(dir, out, notes, measured, gaps, done) : done();
}

/** The report's checks, and the gap-class checks that need it. @param {string} dir @param {Diagnostic[]} out @param {string[]} notes @param {Record<string, unknown>} measured @param {Array<{ id: string, unmet: string | null }>} gaps @param {() => CheckResult} done */
function withReport(dir, out, notes, measured, gaps, done) {
  const r = checkReport(dir);
  out.push(...r.diagnostics);
  for (const g of gaps) {
    const what = GAPS.find((x) => x.id === g.id)?.what ?? g.id;
    if (g.unmet === null) notes.push(`kit gap met: ${g.id}`);
    else if (reports(r.gaps, g.id)) notes.push(`kit gap (reported): ${g.id}: ${g.unmet}`);
    else out.push(t("T190", `${g.id} is unmet (${g.unmet}) and REPORT.md's Kit gaps does not name it. The requirement: ${what}`, `meet it, or write ${g.id} under Kit gaps in REPORT.md with what you needed and the smallest change that would let you say it`, "REPORT.md"));
  }
  measured.gaps = gaps;
  return done();
}
