// Loading a workbench in the page: packages (each a `{ path: text | bytes }` map) through kit/package, then a Program
// built by kit/define's `run`: a workbench file, whose composed record is kit/workbench's, or one package's example,
// which kit/workbench wraps as a one-part workbench (a preset). The host's own parts are the URLs of the modules (a blob URL in the page: kit/package's `rewriteSpecifiers` makes the specifiers
// resolve), the module scope of a Program file, and turning every diagnostic of the kit's into one shape the page
// lists. No decision is made here that the kit makes: each check, each build and each refusal is the kit's.

import { listedDiagnostic } from "./diagnostics.js";
import { KIT_VERSION, run, withScope, moduleScope, fileSiteOf } from "../define/index.js";
import { composedOf, isWorkbench, isPagePart, formatDiagnostic } from "../workbench/index.js";
import { examplePreset, runTests } from "../page/index.js";
import { loadPackage, rewriteSpecifiers, checkManifest, textOf, elementModulePath, customElementModules, MANIFEST_PATH } from "../package/index.js";
import { isDotPath } from "../package/paths.js";
import { listedAt } from "./text-file.js";
import { rewriteWorkbenchFile, WORKBENCH_SPECIFIER } from "./workbench-file.js";

/** @import { ListedDiagnostic } from "./types.js" */

/**
 * What the host gives the loader.
 * @typedef {object} LoadEnv
 * @property {{ define: string, workbench: string }} urls  the URLs of kit/define and kit/workbench, which a package's `kit/define` and a workbench file's `kit/workbench` become: the same modules the host imports
 * @property {(text: string) => string} makeUrl  a URL a module can be imported from: a blob URL in the page
 * @property {(url: string) => Promise<any>} importUrl  `import(url)`, the host's (the kit's modules hold no dynamic import)
 * @property {RenderCheck} renderCheck  the check of a built load's render views, which runs them: kit/page/host's `renderDiagnostics`
 */

/** One thing the render check found, with the view it is of, in whose file it is listed. @typedef {{ code: string, severity: "error" | "warning", message: string, fix?: string, view: { pkg: { label: string }, module: string } }} CheckFinding */
/** What to check: every view, or only what needs no run (a tool's previews). @typedef {"all" | "tools"} CheckScope */
/** @typedef {(loaded: Loaded, importUrl: LoadEnv["importUrl"], scope: CheckScope) => Promise<CheckFinding[]>} RenderCheck */

/**
 * A loaded package as the host keeps it. `urls`: each module's, by path. `modules`: the URL of each custom element's
 * module, and of what it imports, in this version and those it was edited from, by path and the module text it was
 * made of: what tells an edit that gives an element a module no earlier version had.
 * @typedef {{ label: string, name: string, files: Record<string, string | Uint8Array>, urls: Map<string, string>, modules: Map<string, string>, loaded: any }} HostPackage
 */

/** @param {string} source @param {string} message @param {string} [fix] @returns {ListedDiagnostic} */
const loadError = (source, message, fix) => listedDiagnostic(source, { code: "LOAD", severity: "error", message, ...(fix ? { fix } : {}) });

/**
 * What each page's loader (its env) has made of custom elements' modules and of what they import, by path and module
 * text. A page defines an element once, so such a module is the same one for every load that gives it the same text.
 * @type {WeakMap<LoadEnv, Map<string, string>>}
 */
const ELEMENT_URLS = new WeakMap();

/**
 * Loads one package: its modules become URLs (examples with their module scope's epilogue), then kit/package's
 * `loadPackage` checks and imports it. Every module gets a new URL, so no state it holds outlives the files it was
 * made from, but a custom element's module, or one it imports, that this env has made of the same text, imports
 * included: another load must not define the element again.
 * @param {string} label  where it came from (a folder name), for messages
 * @param {Record<string, string | Uint8Array>} given
 * @param {LoadEnv} env
 * @param {HostPackage["modules"]} [earlier]  the `modules` of the version this one is edited from
 * @returns {Promise<{ pkg: HostPackage | null, diagnostics: ListedDiagnostic[] }>}
 */
export async function loadOnePackage(label, given, env, earlier) {
  const page = ELEMENT_URLS.get(env) ?? new Map();
  ELEMENT_URLS.set(env, page);
  const source = `package ${label}`;
  const files = Object.fromEntries(Object.entries(given).filter(([p]) => !isDotPath(p)));
  /** @type {Map<string, string>} */
  const urls = new Map();
  /** @type {Map<string, string>} each module's path and text, as `page` keys it */
  const keys = new Map();
  /** @type {Map<string, string[]>} */
  const imports = new Map();
  const { manifest } = checkManifest(textOf(files[MANIFEST_PATH] ?? "") ?? "");
  if (manifest) {
    const examples = new Set(manifest.examples ?? []);
    /** @type {string[]} the imports of the module being rewritten */
    let asked = [];
    const rewritten = rewriteSpecifiers(files, (p) => { asked.push(p); return /** @type {string} */ (urls.get(p)); }, env.urls.define);
    if (rewritten.diagnostics.length) return { pkg: null, diagnostics: rewritten.diagnostics.map((d) => listedDiagnostic(source, d)) };
    for (const m of rewritten.modules) {
      const text = examples.has(m.path) ? withScope(m.text) : m.text;
      const key = `${m.path}\0${text}`;
      urls.set(m.path, page.get(key) ?? env.makeUrl(text));
      keys.set(m.path, key);
      imports.set(m.path, asked);
      asked = [];
    }
  }
  const loaded = await loadPackage(files, {
    kitVersion: KIT_VERSION,
    importModule: (path) => {
      const url = urls.get(path);
      if (url === undefined) throw new Error(`${path} is not a module of the package`);
      return env.importUrl(url);
    },
  });
  if (loaded.diagnostics.length) return { pkg: null, diagnostics: loaded.diagnostics.map((d) => listedDiagnostic(source, d)) };
  const modules = new Map(earlier);
  const kept = new Set(elementModules(files, loaded.ui));
  // a set's iteration reaches what is added during it
  for (const path of kept) for (const p of imports.get(path) ?? []) kept.add(p);
  for (const path of kept) {
    const key = keys.get(path), url = /** @type {string} */ (urls.get(path));
    if (key !== undefined) { modules.set(key, url); page.set(key, url); }
  }
  return { pkg: { label, name: /** @type {string} */ (loaded.name), files, urls, modules, loaded }, diagnostics: [] };
}

/**
 * The package paths of a UI's custom elements' modules.
 * @param {Record<string, string | Uint8Array>} files  the package's @param {any} ui  its loaded UI, or null
 * @returns {string[]}
 */
export function elementModules(files, ui) {
  const entry = checkManifest(textOf(files[MANIFEST_PATH] ?? "") ?? "").manifest?.entry.ui;
  return entry === undefined ? [] : customElementModules(ui, entry);
}

/**
 * What loading the workbench file (or a preset) made, whatever it got as far as.
 * @typedef {object} Loaded
 * @property {HostPackage[]} packages
 * @property {Record<string, Record<string, string | Uint8Array>>} given  the package files the load was given, by label, those of a package that did not load too: what asking kit/wb about the same workbench takes
 * @property {ListedDiagnostic[]} diagnostics  every diagnostic, errors and warnings, in the order they arose
 * @property {ListedDiagnostic[]} packageDiagnostics  those of `diagnostics` that loading the packages found: they come from no text, so they stand over a text built again (`reloadText`, whose own `diagnostics` hold none)
 * @property {string[]} plan  each wire's plan line
 * @property {any} composed  kit/workbench's composed record, or null
 * @property {any[]} runtimes
 * @property {string} source  the workbench file's text, or the preset's example's
 * @property {string} sourceName
 * @property {Set<string>} textUrls  every URL the text's own module has been imported from, one for each text built (shared with the loads `reloadText` makes of this one): a call made in one of them is made in the text
 * @property {{ kind: "file", path: string } | { kind: "preset", package: string, example: string, wirePage: boolean } | null} program  what the text is, so `reloadText` can build a new one
 * @property {((part: string, params: Record<string, unknown>, more?: { args?: Record<string, unknown>, from?: import("../define/sites.js").Overridden }) => Record<string, any>) | null} rebuild  a preset's rebuild for a build-time param edit (kit/page's examplePreset), which createRun takes as `build`; for a workbench file, one part built again with argument overrides (`run`'s `args`), a Grip's or a Control's preview; null when nothing built
 */

/** @returns {Loaded} */
const nothing = () => ({ packages: [], given: {}, diagnostics: [], packageDiagnostics: [], plan: [], composed: null, runtimes: [], source: "", sourceName: "", textUrls: new Set(), program: null, rebuild: null });

/**
 * The packages of a workbench, loaded; `all` is false when one did not load.
 * @param {Record<string, Record<string, string | Uint8Array>>} packages  by label
 * @param {LoadEnv} env
 */
async function loadPackages(packages, env) {
  const out = { ...nothing(), given: packages };
  for (const [label, files] of Object.entries(packages)) {
    const r = await loadOnePackage(label, files, env);
    out.diagnostics.push(...r.diagnostics);
    if (r.pkg) out.packages.push(r.pkg);
  }
  out.packageDiagnostics = [...out.diagnostics];
  return { out, all: out.diagnostics.length === 0 };
}

/**
 * A diagnostic of kit/define's `run` or of the workbench's check, as the page lists it: placed (text-file.js), its
 * tip as the fix, and printed with both sides of a wire or an edge (kit/workbench).
 * @param {Loaded} out @param {string} source @param {any} d
 * @returns {ListedDiagnostic}
 */
function listedBuild(out, source, d) {
  const at = listedAt(out, d);
  const tip = at.tip || at.fix;
  return listedDiagnostic(source, { ...at, fix: tip, text: formatDiagnostic({ ...at, tip }) });
}

/**
 * The lowering diagnostics of each part's views' reads against the record the part was built with (kit/define's
 * `ui.compile(record).diagnostics`, those under `views.`): a read that defineUI passed and that does not lower for
 * this Program (its result's shape is known only against a Program: U023). Listed when the workbench loads, so an
 * author sees it before a snapshot is built; the page still runs, and the read is `{ error }` in its view's snapshot
 * (H016). Each names its part and the read's place in the UI, in the package's UI module, under the package's own
 * source (`package <label>`, as its K codes are). A tile's or an annotation's
 * lambda that does not lower is not listed here: it is shown where its value would be, as before (a UI serves every
 * Program of its Dialect, and one may lack a param a tile names).
 * @param {Pick<Loaded, "packages" | "composed">} loaded
 * @returns {ListedDiagnostic[]}
 */
export function uiDiagnostics(loaded) {
  /** @type {ListedDiagnostic[]} */
  const found = [];
  for (const part of /** @type {any[]} */ (loaded.composed?.parts ?? [])) {
    const pkg = loaded.packages.find((p) => p.name === part.dialect);
    const ui = pkg?.loaded.ui;
    // only a UI with views is compiled here: a workbench with none loads exactly as it did before views
    if (!pkg || !ui || !Object.keys(ui.views ?? {}).length || part.record === null || typeof part.record !== "object") continue;
    /** @type {any[]} */
    let diagnostics;
    try { diagnostics = ui.compile(part.record).diagnostics; } catch (e) { found.push(listedDiagnostic(`package ${pkg.label}`, { code: "LOAD", severity: "error", message: `part ${part.name}: its UI could not be compiled: ${message(e)}`, file: entryUI(pkg) })); continue; }
    for (const d of diagnostics) {
      if (typeof d.id !== "string" || d.path?.[0] !== "views") continue;
      found.push(listedDiagnostic(`package ${pkg.label}`, { code: d.code, severity: d.severity === "warning" ? "warning" : "error", message: `part ${part.name}: ${d.id}: ${d.message}`, ...(d.tip ? { fix: d.tip } : {}), file: entryUI(pkg) }));
    }
  }
  return found;
}

/**
 * The render check, when a workbench or a preset loads (`env.renderCheck`; kit/view's W codes): each render view's
 * `render` is called on the snapshots of the run's first frames, in a session with no page behind it, and what fails
 * is listed under the view's package, in its render file. The workbench still loads: a view that fails on the page
 * is H015 there. Run again when an edited text is built again (`reloadText`: an Apply, a write-back, an undo): the
 * views' code did not change, but what their gestures may send is judged against the records, which the text did
 * change (a param's declared range, issue 04M7fS). Their later snapshots are the fuzzer's to check (view-fuzz.js).
 * A tool's views need no run, so a text that built has their previews checked though it cannot be run.
 * @param {Loaded} out @param {LoadEnv} env @returns {Promise<Loaded>}
 */
async function withRenderCheck(out, env) {
  if (!out.composed) return out;
  const scope = runnable(out) && !out.diagnostics.some((d) => d.severity === "error") ? "all" : "tools";
  try {
    for (const d of await env.renderCheck(out, env.importUrl, scope)) out.diagnostics.push(listedDiagnostic(`package ${d.view.pkg.label}`, { code: d.code, severity: d.severity, message: d.message, fix: d.fix, file: d.view.module.replace(/^\.\//, "") }));
  } catch (e) { out.diagnostics.push(renderCheckThrew(e)); }
  return out;
}

/**
 * The diagnostic of a render check that threw as a whole: W010, kit/view's code for a check that threw, so it is the
 * render check's own and is replaced with it when a text built again is checked again (core.js).
 * @param {unknown} e @returns {ListedDiagnostic}
 */
export const renderCheckThrew = (e) => listedDiagnostic("composition", { code: "W010", severity: "error", message: `no view could be checked: the render check threw: ${message(e)}`, fix: "this is a fault in the kit or the host, not in a view: report it with this message" });

/** @param {unknown} e */
const message = (e) => (e instanceof Error ? e.message : String(e));

/**
 * Loads packages and a workbench file: its imports resolve (each bare name to its package's Grammar module), the module
 * is imported with its scope, and kit/define's `run` builds what its default export returns, which must be a workbench.
 * @param {{ packages: Record<string, Record<string, string | Uint8Array>>, glue: { path: string, text: string } }} input
 * @param {LoadEnv} env
 * @returns {Promise<Loaded>}
 */
export async function loadWorkbench(input, env) {
  const { out, all } = await loadPackages(input.packages, env);
  out.source = input.glue.text;
  out.sourceName = input.glue.path;
  out.program = { kind: "file", path: input.glue.path };
  if (!all) return out;
  return withRenderCheck(await fileFrom(out, input.glue, env), env);
}

/**
 * A workbench file's text built on packages already loaded, into `out`.
 * @param {Loaded} out @param {{ path: string, text: string }} file @param {LoadEnv} env
 * @returns {Promise<Loaded>}
 */
async function fileFrom(out, file, env) {
  const { path, text } = file;
  /** @type {Record<string, string>} */
  const urls = { [WORKBENCH_SPECIFIER]: env.urls.workbench };
  // a package's name is its Grammar's module, or, for a tool, the module that declares it
  for (const p of out.packages) { const url = p.urls.get(entryImported(p)); if (url !== undefined) urls[p.name] = url; }
  /** @type {ReturnType<typeof rewriteWorkbenchFile>} */
  let rewritten;
  try { rewritten = rewriteWorkbenchFile(text, urls, path); } catch (e) { out.diagnostics.push(loadError("file", message(e))); return out; }
  if (rewritten.text === null) {
    // an import refused (K007) has its line; a handle tested (S301) its place, printed as the check's diagnostics are
    out.diagnostics.push(...rewritten.diagnostics.map((/** @type {any} */ d) => listedDiagnostic("file", d.loc ? { ...d, fix: d.tip, text: formatDiagnostic(d) } : d)));
    return out;
  }
  /** @type {any} */
  let mod;
  const url = env.makeUrl(withScope(rewritten.text));
  out.textUrls.add(url);
  try { mod = await env.importUrl(url); } catch (e) { out.diagnostics.push(loadError("file", `${path} did not load: ${message(e)}`)); return out; }
  const scope = scopeOf(out, "file", text, mod, path);
  if (!scope) return out;
  const record = workbenchOf(out, mod.default, scope, path);
  if (!record) return out;
  const { composed, plan } = composedOf(record);
  out.composed = composed;
  out.plan = plan;
  // a Grip's or a Control's preview of a part's argument: the file's function run again with the override
  out.rebuild = (part, _params, more = {}) => partAgain(mod.default, scope, path, part, more.args && ofPart(composed, part, more.args));
  return finish(out);
}

/**
 * The workbench's record, built from a file's default export, or null with why in `out`. What `run` and the
 * workbench's check say is listed at the file's lines; a file that throws, or does not make a workbench, is H005.
 * @param {Loaded} out @param {unknown} exported @param {import("../define/define.js").BuildOptions} scope @param {string} path
 * @returns {Record<string, any> | null}
 */
function workbenchOf(out, exported, scope, path) {
  /** @param {string} why @param {unknown} [thrown]  what `run` threw, with its place in the file as `site` @returns {null} */
  const refused = (why, thrown) => {
    const site = /** @type {{ site?: { file: string, loc: import("../parse/ast.js").Loc } } | undefined} */ (thrown)?.site;
    out.diagnostics.push(listedBuild(out, "composition", { code: "H005", severity: "error", message: why, tip: 'export default ($) => workbench("<name>").part(<part>).show(<part>)', file: site?.file ?? path, ...(site ? { loc: site.loc } : {}) }));
    return null;
  };
  if (typeof exported !== "function") return refused(`${path}'s default export is ${exported === undefined ? "missing" : `${typeof exported}, not a function`}: a workbench file exports a function that returns its workbench`);
  /** @type {ReturnType<typeof run>} */
  let result;
  try { result = run(/** @type {(params: any) => unknown} */ (exported), scope); } catch (e) { return refused(`${path} did not make its workbench: ${message(e)}`, e); }
  out.diagnostics.push(...result.diagnostics.map((d) => listedBuild(out, "composition", d)));
  if (!result.record) return null;
  if (!isWorkbench(result.record)) return refused(`${path} returns a Program that is not a workbench: return the workbench, with each Program it runs handed to .part`);
  return result.record;
}

/**
 * A part's argument overrides as `run` takes them in a file of several Programs. The page addresses a call within its
 * part's own record, and another part may have a call at the same address, so each such address says its Program.
 * @param {any} composed @param {string} part @param {Record<string, unknown>} args
 */
function ofPart(composed, part, args) {
  const record = composed.parts.find((/** @type {any} */ p) => p.name === part)?.record;
  const own = (/** @type {string} */ a) => !a.startsWith(`${part}/`) && !!record && !!fileSiteOf(record, `arg.${a}`);
  return Object.fromEntries(Object.entries(args).map(([a, value]) => [own(a) ? `${part}/${a}` : a, value]));
}

/**
 * One part of a workbench file built again with argument overrides (`run`'s `args`), for a preview: the part's record,
 * or a throw naming what refused it. A workbench has no params, so a run's params are not read.
 * @param {any} exported @param {import("../define/define.js").BuildOptions} scope @param {string} path @param {string} part @param {Record<string, unknown>} [args]
 */
function partAgain(exported, scope, path, part, args) {
  const result = run(exported, { ...scope, ...(args ? { args } : {}) });
  if (!result.record) throw new Error(`${path} did not build with ${JSON.stringify(args)}: ${result.diagnostics.map((d) => `${d.code} ${d.message}`).join("; ")}`);
  const record = result.programs[part]?.record;
  if (!record) throw new Error(`${path} has no part ${part}`);
  return record;
}

/**
 * The packages of a composed record's parts that have no runtime, each once: a run needs one for every part. A package
 * a workbench file only imports, or whose Program a part holds, needs none.
 * @param {Pick<Loaded, "composed" | "runtimes">} loaded @returns {string[]}
 */
export function withoutRuntime(loaded) {
  const have = new Set(loaded.runtimes.map((r) => r.dialect.name));
  const parts = /** @type {any[]} */ (loaded.composed?.parts ?? []).filter((p) => !isPagePart(p));
  return [...new Set(parts.map((p) => /** @type {string} */ (p.dialect)).filter((d) => !have.has(d)))];
}

/** Whether what loaded can be run: it built, and every part has a runtime. @param {Pick<Loaded, "composed" | "runtimes">} loaded */
export const runnable = (loaded) => !!loaded.composed && withoutRuntime(loaded).length === 0;

/**
 * What a built composed record still needs: the runtimes the run takes, said of the parts that have none (a warning:
 * the workbench is built and checked, and not run), and the views' reads that do not lower.
 * @param {Loaded} out @returns {Loaded}
 */
function finish(out) {
  out.runtimes = out.packages.map((p) => p.loaded.runtime).filter(Boolean);
  const missing = withoutRuntime(out);
  if (missing.length) out.diagnostics.push(listedDiagnostic("composition", { code: "LOAD", severity: "warning", message: `package ${missing.join(", ")} has no runtime, so this is built and not run`, fix: "name a runtime module in the manifest's entry.runtime" }));
  out.diagnostics.push(...uiDiagnostics(out));
  return out;
}

/** @param {HostPackage} p @returns {string} the manifest's UI path */
function entryUI(p) {
  const { manifest } = checkManifest(textOf(p.files[MANIFEST_PATH]) ?? "");
  return manifest?.entry.ui ?? "";
}

/** @param {HostPackage} p @returns {string} the path a workbench file's import of the package names: its grammar's, or its tool's */
function entryImported(p) {
  const { manifest } = checkManifest(textOf(p.files[MANIFEST_PATH]) ?? "");
  return manifest?.entry.grammar ?? manifest?.entry.tool ?? "";
}

/**
 * The URL of a custom element's module, named as the UI names it (`./field.js`): kit/package's `elementModulePath`
 * decides the package path (and reports a manifest it cannot read); the host only looks the path up. A null url is a
 * package without that module (or a module that leaves it).
 * @param {Pick<HostPackage, "files" | "urls">} p @param {string} module
 * @returns {{ url: string | null, diagnostics: import("../package/package.js").PackageDiagnostic[] }}
 */
export function elementModuleUrl(p, module) {
  const { path, diagnostics } = elementModulePath(p.files, module);
  return { url: path === null ? null : p.urls.get(path) ?? null, diagnostics };
}

/**
 * A Program file's module scope (kit/define's moduleScope), or null with its diagnostic in `out`.
 * @param {Loaded} out @param {string} source @param {string} text @param {any} mod @param {string} path
 */
function scopeOf(out, source, text, mod, path) {
  try { return moduleScope(text, mod); } catch (e) { out.diagnostics.push(loadError(source, `${path}'s top level could not be read: ${message(e)}`)); return null; }
}

/**
 * Loads packages and one package's example as a one-part workbench shown on the page: a preset.
 * @param {{ packages: Record<string, Record<string, string | Uint8Array>>, package: string, example: string, wirePage?: boolean }} input  `package` is the package's name; `wirePage: false` hides the page's controls, as a test's run needs (Open on a failed test)
 * @param {LoadEnv} env
 * @returns {Promise<Loaded>}
 */
export async function loadPreset(input, env) {
  const { out, all } = await loadPackages(input.packages, env);
  out.sourceName = input.example;
  out.program = { kind: "preset", package: input.package, example: input.example, wirePage: input.wirePage ?? true };
  if (!all) return out;
  const pkg = out.packages.find((p) => p.name === input.package);
  const url = pkg?.urls.get(input.example);
  if (!pkg || url === undefined) { out.diagnostics.push(loadError("preset", `package ${input.package} has no example ${input.example}`)); return out; }
  out.source = textOf(pkg.files[input.example]) ?? "";
  return withRenderCheck(await presetFrom(out, pkg, url, input.example, input.wirePage ?? true, env), env);
}

/**
 * A preset's example built from its module's URL on packages already loaded, into `out` (whose `source` is its text).
 * @param {Loaded} out @param {HostPackage} pkg @param {string} url @param {string} example @param {boolean} wirePage @param {LoadEnv} env
 * @returns {Promise<Loaded>}
 */
async function presetFrom(out, pkg, url, example, wirePage, env) {
  const input = { example, wirePage };
  out.textUrls.add(url);
  /** @type {any} */
  let mod;
  try { mod = await env.importUrl(url); } catch (e) { out.diagnostics.push(loadError("preset", `${input.example} did not load: ${message(e)}`)); return out; }
  const build = scopeOf(out, "preset", out.source, mod, input.example);
  if (!build) return out;
  // kit/page builds it alone, through kit/define's run, so a build-time read of $ is answered and recorded; its
  // declared Controls are wired by name to the inputs they play (declared Controls, 2026-11-27)
  const made = examplePreset(pkg.name, mod.default, build, { wirePage: input.wirePage, path: input.example });
  // a diagnostic made in another module (a library's function) names that module, whose line its `loc` is; one placed
  // in no module has no line
  out.diagnostics.push(...made.diagnostics.map((d) => listedBuild(out, made.composed ? "composition" : "preset", d)));
  if (!made.composed) return out;
  out.composed = made.composed;
  out.plan = made.plan;
  out.rebuild = made.build;
  return finish(out);
}

/**
 * A new text of a loaded Program (the editor's Apply, a write-back, an undo) built on the packages already loaded,
 * which are not fetched or imported again: a workbench file's text as `loadWorkbench` builds it, a preset's
 * example with its package's specifiers rewritten (kit/package's `rewriteSpecifiers`, to the modules already loaded)
 * and its module scope. The result is a Loaded whose `composed` is null when the text does not build, with why; one
 * that builds carries the render check of its views on the new records (`withRenderCheck`), as a load's does.
 * @param {Loaded} loaded @param {string} text @param {LoadEnv} env
 * @returns {Promise<Loaded>}
 */
export async function reloadText(loaded, text, env) {
  const out = { ...nothing(), packages: loaded.packages, given: loaded.given, packageDiagnostics: loaded.packageDiagnostics, source: text, sourceName: loaded.sourceName, textUrls: loaded.textUrls, program: loaded.program };
  const program = loaded.program;
  if (!program) { out.diagnostics.push(loadError("editor", "nothing is loaded, so there is no Program to build the text of")); return out; }
  if (program.kind === "file") return withRenderCheck(await fileFrom(out, { path: program.path, text }, env), env);
  const pkg = loaded.packages.find((p) => p.name === program.package);
  if (!pkg) { out.diagnostics.push(loadError("editor", `package ${program.package} is not loaded`)); return out; }
  const rewritten = rewriteSpecifiers({ ...pkg.files, [program.example]: text }, (p) => /** @type {string} */ (pkg.urls.get(p)), env.urls.define);
  if (rewritten.diagnostics.length) { out.diagnostics.push(...rewritten.diagnostics.map((d) => listedDiagnostic(`package ${pkg.label}`, d))); return out; }
  const mine = [...rewritten.modules].find((m) => m.path === program.example);
  if (!mine) { out.diagnostics.push(loadError("editor", `${program.example} is not a module of package ${pkg.name}`)); return out; }
  return withRenderCheck(await presetFrom(out, pkg, env.makeUrl(withScope(mine.text)), program.example, program.wirePage, env), env);
}

/**
 * What a replay of a run's log takes as `build` when the log holds text edits: a build from whichever text the run
 * hands it, every text of the log built first on the packages loaded (a replay cannot wait for one). Null when the load
 * has no rebuild. Throws, naming why, for a text that does not build.
 * @param {Loaded} loaded  the load the run began on @param {{ inputs: Array<Record<string, any>> }} log @param {LoadEnv} env
 * @returns {Promise<((part: string, params: Record<string, unknown>, more?: { text?: string, args?: Record<string, unknown>, from?: import("../define/sites.js").Overridden }) => Record<string, any>) | null>}
 */
export async function replayBuild(loaded, log, env) {
  const first = loaded.rebuild;
  /** @type {Map<string, NonNullable<Loaded["rebuild"]>>} */
  const builds = new Map();
  for (const e of log.inputs) {
    if (e.kind !== "rebuild" || typeof e.text !== "string" || builds.has(e.text)) continue;
    const next = e.text === loaded.source ? loaded : await reloadText(loaded, e.text, env);
    if (!next.rebuild) throw new Error(`a text of the log does not build on the packages loaded: ${next.diagnostics.map((d) => d.text).join("; ")}`);
    builds.set(e.text, next.rebuild);
  }
  if (!first) return null;
  return (part, params, more = {}) => {
    const { text, ...rest } = more;
    const build = text === undefined ? first : builds.get(text);
    if (!build) throw new Error("the replay was handed a text its log does not hold");
    return build(part, params, rest.args ? rest : undefined);
  };
}

/**
 * Loads packages alone (no workbench file yet), so the page can list their examples as presets and show their diagnostics.
 * @param {Record<string, Record<string, string | Uint8Array>>} packages
 * @param {LoadEnv} env
 * @returns {Promise<Loaded>}
 */
export async function loadPackagesOnly(packages, env) {
  return (await loadPackages(packages, env)).out;
}

/** The loaded packages that have manifest tests, with them: the packages a Tests row is for. Tests are optional, so a package with none has no row. @param {Loaded} loaded */
export function packagesWithTests(loaded) {
  return loaded.packages.filter((p) => (p.loaded.tests ?? []).length).map((p) => ({ name: p.name, tests: /** @type {any[]} */ (p.loaded.tests) }));
}

/**
 * Runs every loaded package's manifest tests (kit/page's runTests), one package at a time, each example imported from
 * the package's own module URLs with its module scope. `options` are runTests': signal, onProgress, yieldFn, budgetMs.
 * @param {Loaded} loaded @param {LoadEnv} env @param {{ signal?: AbortSignal, onProgress?: (fraction: number) => void, budgetMs?: number, yieldFn?: () => Promise<void> }} [options]
 * @returns {Promise<Array<{ package: string, results: any[], diagnostics: any[], cancelled?: true }>>}
 */
export async function runLoadedTests(loaded, env, options = {}) {
  /** @type {Array<{ package: string, results: any[], diagnostics: any[], cancelled?: true }>} */
  const out = [];
  const withTests = packagesWithTests(loaded);
  for (const [i, { name }] of withTests.entries()) {
    const pkg = /** @type {HostPackage} */ (loaded.packages.find((p) => p.name === name));
    const r = await runTests(pkg.loaded, {
      importModule: (path) => env.importUrl(/** @type {string} */ (pkg.urls.get(path))),
      buildOptions: (path, mod) => moduleScope(textOf(pkg.files[path]) ?? "", mod),
      ...options,
      ...(options.onProgress ? { onProgress: (/** @type {number} */ f) => options.onProgress?.((i + f) / withTests.length) } : {}),
    });
    out.push({ package: name, ...r });
    if (r.cancelled) break;
  }
  return out;
}
