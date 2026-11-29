// SPIKE (leaf lE1NU0, 2026-11-29): loads a workbench Program and its part Programs in Node, as the page host loads a
// glue (kit/page/host/load.js), and hands back what createSession takes. Not kept code.
//
// A workbench Program names each part's Program by file, so a workbench is 1 + N Program files, each built by its own
// Grammar through kit/define's `run` path (a part file is exactly a package example).
import { fileURLToPath, pathToFileURL } from "node:url";
import { loadOnePackage } from "../../kit/page/host/load.js";
import { rewriteGlue } from "../../kit/compose/index.js";
import { run, withScope, moduleScope, siteOf } from "../../kit/define/index.js";
import { checkManifest, textOf, MANIFEST_PATH } from "../../kit/package/index.js";
import { elaborate } from "./elaborate.js";

const kit = (/** @type {string} */ p) => new URL(`../../kit/${p}`, import.meta.url).href;
export const ENV = {
  urls: { define: kit("define/index.js"), compose: kit("compose/index.js") },
  makeUrl: (/** @type {string} */ text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (/** @type {string} */ url) => import(url),
};
const GRAMMAR_URL = pathToFileURL(fileURLToPath(new URL("./workbench.grammar.js", import.meta.url))).href;
const line = (/** @type {any} */ d) => d.line ?? d.loc?.start?.line ?? d.loc?.line ?? 0;

/**
 * @param {{ packages: Record<string, Record<string, string | Uint8Array>>, files: Record<string, string>, entry?: string }} input
 * @param {{ args?: Record<string, unknown> }} [more]  argument overrides for the workbench Program itself (kit/define's run)
 */
export async function loadWorkbenchProgram(input, more = {}) {
  const entry = input.entry ?? "workbench.js";
  /** @type {any[]} */
  const diagnostics = [];
  const packages = [];
  for (const [label, files] of Object.entries(input.packages)) {
    const r = await loadOnePackage(label, files, ENV);
    diagnostics.push(...r.diagnostics);
    if (r.pkg) packages.push(r.pkg);
  }
  const out = { record: /** @type {any} */ (null), diagnostics, composed: /** @type {any} */ (null), plan: /** @type {string[]} */ ([]), loaded: /** @type {any} */ (null) };
  if (diagnostics.length) return out;
  /** @type {Record<string, string>} */
  const urls = { "kit/compose": ENV.urls.compose, "kit/define": ENV.urls.define, workbench: GRAMMAR_URL };
  for (const p of packages) { const g = checkManifest(textOf(p.files[MANIFEST_PATH]) ?? "").manifest?.entry.grammar; const url = g && p.urls.get(g); if (url) urls[p.name] = url; }
  /** @param {string} path */
  const importProgram = async (path) => {
    const text = input.files[path];
    if (text === undefined) return { problem: `there is no file ${path}` };
    const rewritten = rewriteGlue(text, urls, path);
    if (rewritten.text === null) return { problem: rewritten.diagnostics.map((d) => `${d.code} ${d.message}`).join("; ") };
    const mod = await ENV.importUrl(ENV.makeUrl(withScope(rewritten.text)));
    return { text, mod };
  };

  /**
   * A workbench Program and its parts, each part's Program from the file the Program names; a part whose package is
   * "workbench" is loaded the same way (nesting, part 2).
   * @param {string} path @param {Record<string, unknown> | undefined} args @returns {Promise<any>}
   */
  const loadTree = async (path, args) => {
    // the workbench Program, through kit/define's run: its own checks, its sites, and argument overrides
    const wb = await importProgram(path);
    if (!wb.mod) { diagnostics.push({ code: "LOAD", severity: "error", message: wb.problem, file: path, line: 0 }); return null; }
    const built = run(wb.mod.default, { ...moduleScope(wb.text, wb.mod), ...(args ? { args } : {}) });
    diagnostics.push(...built.diagnostics.map((d) => ({ ...d, severity: d.severity ?? "error", file: path, line: line(d) })));
    if (!built.record) return null;
    const tree = { file: path, text: wb.text, record: built.record, parts: /** @type {Record<string, any>} */ ({}) };
    let i = 0;
    for (const [part, decl] of /** @type {Array<[string, { package: string, program: string }]>} */ (built.record.part ?? [])) {
      const at = { file: path, line: siteOf(built.record, `arg.${built.record.name}.part#${i++}:1`)?.loc.start?.line ?? 0 };
      if (decl.package === "workbench") {
        const sub = await loadTree(decl.program, undefined);
        if (sub && sub.record.name !== part) diagnostics.push({ code: "G304", severity: "error", message: `part '${part}': ${decl.program} names its Program '${sub.record.name}'; the two names must be one`, ...at });
        if (sub) tree.parts[part] = { tree: sub };
        continue;
      }
      const p = await importProgram(decl.program);
      if (!p.mod) { diagnostics.push({ code: "G302", severity: "error", message: `part '${part}': ${p.problem}`, ...at }); continue; }
      let b;
      try { b = p.mod.default(Object.freeze({})); } catch (e) { diagnostics.push({ code: "G302", severity: "error", message: `part '${part}': ${decl.program} threw: ${/** @type {Error} */ (e).message.split("\n")[0]}`, ...at }); continue; }
      const h = b?.out?.["?"];   // an instance builder answers handles only: any handle names its part and its Dialect
      const made = { dialect: h?.dialect, name: h?.part };
      if (made.dialect !== decl.package) { diagnostics.push({ code: "G303", severity: "error", message: `part '${part}' names the package '${decl.package}', and ${decl.program} builds a Program of '${made.dialect}'`, ...at }); continue; }
      if (made.name !== part) { diagnostics.push({ code: "G304", severity: "error", message: `part '${part}': ${decl.program} names its Program '${made.name}'; the two names must be one`, ...at }); continue; }
      tree.parts[part] = { builder: b };
    }
    return tree;
  };
  const tree = await loadTree(entry, more.args);
  out.record = tree?.record ?? null;
  if (!tree || diagnostics.some((d) => d.severity === "error")) return out;

  // kit/compose judges it (elaborate.js), and the result is what the page host's session takes
  const runtimes = packages.map((p) => p.loaded.runtime).filter(Boolean);
  const options = { packages: packages.map((p) => p.loaded), runtimes };
  const e = elaborate(tree, options);
  diagnostics.push(...e.diagnostics);
  out.composed = e.composed;
  out.plan = e.plan;
  out.loaded = { packages, diagnostics, plan: e.plan, composition: e.composition, composed: e.composed, runtimes, source: tree.text, sourceName: entry, options, program: { kind: "glue", path: entry }, rebuild: null };
  return out;
}

/** @param {any[]} diagnostics */
export const print = (diagnostics) => diagnostics.map((d) => `${d.file ?? "?"}:${d.line ?? line(d)}: ${d.code}${d.severity === "warning" ? " (warning)" : ""} ${d.message}${d.fix ? `\n    fix: ${d.fix}` : ""}`).join("\n");
