// SPIKE (leaves lE1NU0 and wPQDbH, 2026-11-29): loads a one-file workbench Program in Node, as the page host loads a
// glue (kit/page/host/load.js), and hands back what createSession takes. Not kept code.
//
// kit/define's `run` cannot build this file: a Program file builds one Program, and here each part's Program opens
// before the workbench's does (B016, probes/api-limits.js case 8). So the file's function is called the way
// kit/compose's callGlue calls a glue's: with the argument overrides in force for every Program it makes (the
// workbench's own and each part's), and a `$` that has no params.
import { fileURLToPath, pathToFileURL } from "node:url";
import { loadOnePackage } from "../../kit/page/host/load.js";
import { rewriteGlue } from "../../kit/compose/index.js";
import { withScope, moduleScope, BuildError, GENERATED_VIEWS } from "../../kit/define/index.js";
import { programOf } from "../../kit/define/grammar.js";
import { overridesOf, withOverrides, settleOverrides } from "../../kit/define/sites.js";
import { checkManifest, textOf, MANIFEST_PATH } from "../../kit/package/index.js";
import { elaborate } from "./elaborate.js";
import { madeBy } from "./surface.js";

const kit = (/** @type {string} */ p) => new URL(`../../kit/${p}`, import.meta.url).href;
export const ENV = {
  urls: { define: kit("define/index.js"), compose: kit("compose/index.js") },
  makeUrl: (/** @type {string} */ text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (/** @type {string} */ url) => import(url),
};
const SURFACE_URL = pathToFileURL(fileURLToPath(new URL("./surface.js", import.meta.url))).href;
const line = (/** @type {any} */ d) => d.line ?? d.loc?.start?.line ?? d.loc?.line ?? 0;
const SHAPE = 'export default ($) => { const <part> = <package>("<part>")…; return workbench("<name>").part(<part>)…; }';

/** The first line of `url` on an error's stack: where the Program's own code was when it threw. @param {unknown} e @param {string} url */
const thrownAt = (e, url) => { const i = String(/** @type {any} */ (e)?.stack).indexOf(`${url}:`); return i < 0 ? 0 : Number.parseInt(String(/** @type {any} */ (e).stack).slice(i + url.length + 1), 10) || 0; };

/** A workbench Program's `$`: it has no params (each part keeps its own), so a read is refused, never `undefined`. */
const noParams = () => new Proxy({}, { get(_t, prop) { if (typeof prop === "symbol") return undefined; throw Object.assign(new Error(`the workbench Program's code reads $.${prop}, and a workbench has no params: each part keeps its own`), { code: "G305" }); } });

/**
 * Calls the file's function with the overrides in force and settles them, as callGlue does (a call the built Programs
 * number otherwise is placed by call order on a second call).
 * @param {(params: any) => unknown} fn @param {Record<string, unknown> | undefined} args @param {any} plan @returns {{ builder: any, parts: Map<string, any> } | undefined}
 */
function call(fn, args, plan) {
  const overrides = args && Object.keys(args).length ? overridesOf(args, plan) : null;
  const made = madeBy(withOverrides(overrides, () => fn(noParams())));
  if (!made || !overrides) return made;
  const { missing, plan: again } = settleOverrides(overrides, [made.builder, ...made.parts.values()].map((b) => programOf(b)).filter((p) => p !== undefined));
  if (again) return call(fn, args, again);
  if (missing.length) throw new TypeError(`no call of the workbench Program or its parts is at ${missing.map((m) => `'${m}'`).join(", ")}`);
  return made;
}

/**
 * @param {{ packages: Record<string, Record<string, string | Uint8Array>>, text: string, path?: string }} input  the packages, and the one file
 * @param {{ args?: Record<string, unknown> }} [more]  argument overrides, by Argument address, for the workbench Program and its parts
 */
export async function loadWorkbenchProgram(input, more = {}) {
  const path = input.path ?? "workbench.js";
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
  const fail = (/** @type {string} */ code, /** @type {string} */ message, /** @type {number} */ at, /** @type {string} */ fix = "") => { diagnostics.push({ code, severity: "error", message, file: path, line: at, ...(fix ? { fix } : {}) }); return out; };
  /** @type {Record<string, string>} */
  const urls = { "kit/compose": ENV.urls.compose, "kit/define": ENV.urls.define, workbench: SURFACE_URL };
  for (const p of packages) { const g = checkManifest(textOf(p.files[MANIFEST_PATH]) ?? "").manifest?.entry.grammar; const url = g && p.urls.get(g); if (url) urls[p.name] = url; }
  const rewritten = rewriteGlue(input.text, urls, path);
  if (rewritten.text === null) { diagnostics.push(...rewritten.diagnostics.map((d) => ({ ...d, file: path, line: line(d) }))); return out; }
  const url = ENV.makeUrl(withScope(rewritten.text));
  let mod;
  try { mod = await ENV.importUrl(url); } catch (e) { return fail("LOAD", `${path} did not load: ${/** @type {Error} */ (e).message}`, 0); }
  if (typeof mod.default !== "function") return fail("G301", `${path}'s default export is not a function`, 0, SHAPE);

  let made;
  try { made = call(mod.default, more.args, null); } catch (e) {
    if (e instanceof TypeError && more.args) throw e;   // an address no call reaches: the host's mistake
    if (e instanceof BuildError) { diagnostics.push(...e.diagnostics.map((d) => ({ ...d, file: path, line: line(d) }))); return out; }
    const code = /** @type {any} */ (e)?.code;
    return fail(typeof code === "string" ? code : "G300", typeof code === "string" ? /** @type {Error} */ (e).message : `${path}'s code threw: ${/** @type {Error} */ (e).message}`, thrownAt(e, url));
  }
  if (!made) return fail("G301", `${path}'s default export did not return a workbench Program's chain`, 0, SHAPE);
  const build = moduleScope(input.text, mod);
  const own = made.builder.check().map((/** @type {any} */ d) => ({ ...d, severity: d.severity ?? "error", message: spoken(d), fix: tipFor(d), file: path, line: line(d) }));
  diagnostics.push(...own);
  if (own.some((/** @type {any} */ d) => d.severity === "error")) return out;
  out.record = made.builder.build();

  // kit/compose judges it (elaborate.js), and the result is what the page host's session takes
  const runtimes = packages.map((p) => p.loaded.runtime).filter(Boolean);
  const options = { packages: packages.map((p) => p.loaded), runtimes, build };
  const e = elaborate({ record: out.record, parts: made.parts }, options);
  diagnostics.push(...e.diagnostics.map((d) => ({ ...d, file: path })));
  out.composed = e.composed;
  out.plan = e.plan;
  out.loaded = { packages, diagnostics, plan: e.plan, composition: e.composition, composed: e.composed, runtimes, source: input.text, sourceName: path, textUrls: new Set([url]), options, program: { kind: "glue", path }, rebuild: null };
  return out;
}

/**
 * The generated builder's B003 in the surface's words: the Grammar's data form of a handle has a `part` key the
 * author never wrote, and "name one of" is not how a part gets into a workbench.
 * @param {any} d
 */
const spoken = (d) => (d.code === "B003" ? d.message.replace(", key 'part'", "") : d.message);
/** @param {any} d */
const tipFor = (d) => {
  const part = d.code === "B003" && /there is no part '([^']+)'/.exec(d.message);
  if (part) return `hand the part to the workbench: .part(${part[1]})`;
  if (d.code === "B003" && /there is no node/.test(d.message)) return `${d.tip}; or a generated view: ${GENERATED_VIEWS.join(", ")}; or a view, <part>.view.<view>`;
  if (d.code === "B002" && / as a part$/.test(d.message)) return "a workbench takes each part once, and each part has its own name: <package>(\"<name>\")";
  return d.fix ?? d.tip;
};

/** @param {any[]} diagnostics */
export const print = (diagnostics) => diagnostics.map((d) => `${d.file ?? "?"}:${d.line ?? line(d)}: ${d.code}${d.severity === "warning" ? " (warning)" : ""} ${d.message}${d.fix ?? d.tip ? `\n    fix: ${d.fix ?? d.tip}` : ""}`).join("\n");
