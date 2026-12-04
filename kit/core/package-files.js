// The source files of what is loaded: each package's manifest and the files it lists, read from what the load was
// given, so a package that did not load can be read too. A text file can be edited: the edit is a new version of the
// package in memory (one for each package that has edits), with the manifest's hashes written here, loaded and checked as any package is
// (project/2026-12-03-package-edits-origin-reload-draft.md, stage 2). A package leaves the page as a bundle. Nothing
// is fetched, and nothing is written to disk.

import { MANIFEST_PATH, textOf, checkManifest, hashText, writeBundle } from "../package/index.js";
import { bytesOf, withoutBom } from "../package/content.js";
import { isDotPath, isModulePath, isPackagePath } from "../package/paths.js";
import { loadOnePackage, elementModules } from "./load.js";

/** @import { Loaded, LoadEnv, HostPackage } from "./load.js" */
/** @import { PackageFile, PackageFiles, FileRead } from "./types.js" */
/** @import { EditorDiagnostic } from "./editor.js" */
/** The packages of a load, in one version of each: what a history step holds beside the text. @typedef {Pick<Loaded, "packages" | "given" | "packageDiagnostics">} PackageSet */

/** What a manifest makes of a file, in the order the files are listed. `LIBRARY`: one in `lib`, or a module listed in `files` alone, which the others import. `OTHER`: any other file listed in `files` alone (a data file, a license). */
export const FILE_ROLE = Object.freeze(/** @type {const} */ ({
  DIALECT: "dialect", GRAMMAR: "grammar", RUNTIME: "runtime", UI: "ui", TOOL: "tool", MODULE: "module", LIBRARY: "library",
  OTHER: "other", EXAMPLE: "example", REFUSAL: "refusal", MANIFEST: "manifest",
}));

/** What reading a file found: its text, or why there is none to show. */
export const FILE_STATE = Object.freeze(/** @type {const} */ ({ TEXT: "text", BINARY: "binary", LARGE: "large", MISSING: "missing" }));

/** The largest file read as text. */
export const MAX_SHOWN_BYTES = 200_000;

const ENTRIES = /** @type {const} */ ([["dialect", FILE_ROLE.DIALECT], ["grammar", FILE_ROLE.GRAMMAR], ["runtime", FILE_ROLE.RUNTIME], ["ui", FILE_ROLE.UI], ["tool", FILE_ROLE.TOOL]]);

/** @param {unknown} v @returns {Record<string, any>} */
const object = (v) => (typeof v === "object" && v !== null && !Array.isArray(v) ? v : {});
/** @param {unknown} v @returns {unknown[]} */
const array = (v) => (Array.isArray(v) ? v : []);

/**
 * A package's manifest read as far as it reads: one that kit/package refuses still says what it lists.
 * @param {Record<string, string | Uint8Array>} given @returns {Record<string, any> | null}
 */
function manifestOf(given) {
  try { return object(JSON.parse(withoutBom(textOf(given[MANIFEST_PATH] ?? "") ?? ""))); } catch { return null; }
}

/**
 * The paths a package lists, its manifest included, each with its role. A manifest that is not JSON lists nothing, so
 * every file given that a package could hold (what its download holds) is listed, for a person to find the fault.
 * @param {Record<string, string | Uint8Array>} given @param {Record<string, any> | null} manifest
 * @returns {Map<string, PackageFile["role"]>}
 */
function listedIn(given, manifest) {
  const paths = manifest ? Object.keys(object(manifest.files)) : Object.keys(given).filter(isPackagePath);
  /** @type {Map<string, PackageFile["role"]>} */
  const roles = new Map(paths.filter((p) => !isDotPath(p)).map((p) => [p, FILE_ROLE.OTHER]));
  /** The paths a field of the manifest has named. @type {Set<string>} */
  const named = new Set();
  /** @param {unknown} path @param {PackageFile["role"]} role  the first to name a path says what it is */
  const mark = (path, role) => { if (typeof path === "string" && roles.has(path) && !named.has(path)) { named.add(path); roles.set(path, role); } };
  for (const [key, role] of ENTRIES) mark(object(manifest?.entry)[key], role);
  for (const p of array(manifest?.modules)) mark(p, FILE_ROLE.MODULE);
  for (const p of array(manifest?.lib)) mark(p, FILE_ROLE.LIBRARY);
  for (const p of array(manifest?.examples)) mark(p, FILE_ROLE.EXAMPLE);
  for (const r of array(manifest?.refusals)) mark(object(r).module, FILE_ROLE.REFUSAL);
  if (manifest) for (const p of roles.keys()) if (isModulePath(p)) mark(p, FILE_ROLE.LIBRARY);
  if (Object.hasOwn(given, MANIFEST_PATH)) roles.set(MANIFEST_PATH, FILE_ROLE.MANIFEST);
  return roles;
}

/**
 * Every package a load was given, in its order, each with the files its manifest lists, by role and then as listed.
 * @param {Pick<Loaded, "given" | "packages">} loaded @returns {PackageFiles[]}
 */
export function packageFiles(loaded) {
  const order = /** @type {string[]} */ (Object.values(FILE_ROLE));
  return Object.entries(loaded.given).map(([label, given]) => {
    const manifest = manifestOf(given);
    const name = loaded.packages.find((p) => p.label === label)?.name ?? (typeof manifest?.name === "string" && manifest.name ? manifest.name : label);
    const files = [...listedIn(given, manifest)]
      .map(([path, role]) => ({ path, role, bytes: Object.hasOwn(given, path) ? bytesOf(given[path]).length : 0 }))
      .sort((a, b) => order.indexOf(a.role) - order.indexOf(b.role));
    return { label, name, files };
  });
}

/**
 * One listed file of a package. A file the package does not list, or lists and the load was not given, is missing.
 * @param {Pick<Loaded, "given" | "packages">} loaded @param {string} label @param {string} path
 * @returns {FileRead}
 */
export function readPackageFile(loaded, label, path) {
  const given = Object.hasOwn(loaded.given, label) ? loaded.given[label] : null;
  if (!given || !Object.hasOwn(given, path) || !listedIn(given, manifestOf(given)).has(path)) return { state: FILE_STATE.MISSING, bytes: 0 };
  const bytes = bytesOf(given[path]).length;
  if (bytes > MAX_SHOWN_BYTES) return { state: FILE_STATE.LARGE, bytes };
  const text = textOf(given[path]);
  return text === null || text.includes("\0") ? { state: FILE_STATE.BINARY, bytes } : { state: FILE_STATE.TEXT, bytes, text };
}

/** Why a file that reads as text is not edited. */
export const FILE_LOCK = Object.freeze({
  NO_PROGRAM: "no Program is open, and an edit starts a run of one: open a workbench file or an example",
  MANIFEST: "the manifest is read only here: the kit writes its hashes as another file is applied",
  REFUSED_MANIFEST: "the package's manifest is refused (see the diagnostics), so no hash can be written in it: download the package, mend its manifest and upload it again",
});

/**
 * Why a text file is read only, or null for one that can be edited.
 * @param {Pick<Loaded, "given">} loaded @param {string} label @param {string} path @param {boolean} program  whether a Program is open
 * @returns {string | null}
 */
export function lockOf(loaded, label, path, program) {
  if (!program) return FILE_LOCK.NO_PROGRAM;
  if (path === MANIFEST_PATH) return FILE_LOCK.MANIFEST;
  return checkManifest(textOf(loaded.given[label]?.[MANIFEST_PATH] ?? "") ?? "").manifest ? null : FILE_LOCK.REFUSED_MANIFEST;
}

/** A text with each line ending as a textarea gives it. @param {string} text */
export const lineFeeds = (text) => text.replace(/\r\n?/g, "\n");

/** `draft` with the line endings of `was`, when every line of that ended in CRLF. @param {string} was @param {string} draft */
const endedAs = (was, draft) => (was.includes("\r\n") && !/(^|[^\r])\n/.test(was) ? lineFeeds(draft).replace(/\n/g, "\r\n") : draft);

/**
 * A manifest's text with one file's hash written in it; every other value, `origin` among them, the keys' order and a
 * byte order mark are kept.
 * @param {string} text @param {string} path @param {string} hash
 */
function rehashed(text, path, hash) {
  const m = JSON.parse(withoutBom(text));
  m.files[path] = hash;
  return `${text.startsWith("\ufeff") ? "\ufeff" : ""}${JSON.stringify(m, null, 2)}\n`;
}

/**
 * What an edit changed that this page may not take up: a custom element's module that is a module no earlier version
 * had. A page defines an element once.
 * @param {HostPackage | undefined} before @param {HostPackage} after @returns {EditorDiagnostic[]}
 */
function redefined(before, after) {
  if (!before) return [];
  const had = new Set(before.modules.values());
  return elementModules(after.files, after.loaded.ui).filter((path) => !had.has(/** @type {string} */ (after.urls.get(path)))).map((path) => ({
    code: "H015", severity: "warning",
    message: `package ${after.label}: ${path}, a custom element's module, changed, and a page defines an element once, so its view keeps the first definition or shows its part's text, however the file now reads`,
    fix: "download the package and open it in a page loaded afresh",
  }));
}

/** A person's new text of one package file. @typedef {{ label: string, path: string, draft: string }} PackageDraft */

/**
 * A new version of one package of a set, with some files' texts replaced: their bytes, the manifest with their hashes,
 * and the package loaded and checked from them. `set` is null when every draft is its file's text as it is (line
 * endings apart). The other packages, and every other label's files, are the set's own.
 * @param {PackageSet} from @param {string} label @param {ReadonlyArray<Omit<PackageDraft, "label">>} drafts @param {LoadEnv} env
 * @returns {Promise<{ ok: true, set: PackageSet | null, warnings: EditorDiagnostic[] } | { ok: false, diagnostics: EditorDiagnostic[] }>}
 */
async function editPackage(from, label, drafts, env) {
  const what = `the edit of ${label}/${drafts.map((d) => d.path).join(", ")}`;
  /** @param {string} why @returns {EditorDiagnostic} */
  const nothingKept = (why) => ({ code: "H012", severity: "error", message: `${what}: ${why}, so nothing is kept` });
  /** @param {string} why */
  const no = (why) => ({ ok: /** @type {const} */ (false), diagnostics: [nothingKept(why)] });
  /** @type {Record<string, Uint8Array>} the new bytes of each file that changes */
  const changed = {};
  for (const { path, draft } of drafts) {
    const was = readPackageFile(from, label, path);
    if (was.state !== FILE_STATE.TEXT) return no(`${path} is not a text file the page holds (${was.state})`);
    const locked = lockOf(from, label, path, true);
    if (locked) return no(locked);
    if (lineFeeds(draft) === lineFeeds(was.text)) continue;
    const text = endedAs(was.text, draft);
    const bytes = new TextEncoder().encode(text);
    if (bytes.length > MAX_SHOWN_BYTES) return no(`${path}: ${bytes.length} bytes is more than the ${MAX_SHOWN_BYTES} the page edits`);
    if (text.includes("\0")) return no(`${path}: a file that holds a NUL is binary`);
    changed[path] = bytes;
  }
  if (!Object.keys(changed).length) return { ok: true, set: null, warnings: [] };
  const given = from.given[label];
  let manifest = /** @type {string} */ (textOf(given[MANIFEST_PATH]));
  for (const [path, bytes] of Object.entries(changed)) manifest = rehashed(manifest, path, await hashText(bytes));
  const files = { ...given, ...changed, [MANIFEST_PATH]: new TextEncoder().encode(manifest) };
  const before = from.packages.find((p) => p.label === label);
  const { pkg, diagnostics } = await loadOnePackage(label, files, env, before?.modules);
  if (!pkg) {
    /** @type {EditorDiagnostic[]} */
    const found = diagnostics.map((d) => ({ code: d.code, severity: d.severity, message: `package ${label}${d.file ? `, ${d.file}${d.line ? `:${d.line}` : ""}` : ""}: ${d.message}`, ...(d.fix ? { fix: d.fix } : {}) }));
    return { ok: false, diagnostics: [nothingKept("the new version does not load"), ...found] };
  }
  const packages = Object.keys(from.given).flatMap((l) => (l === label ? [pkg] : from.packages.filter((p) => p.label === l)));
  const packageDiagnostics = from.packageDiagnostics.filter((d) => d.source !== `package ${label}`);
  return { ok: true, set: { packages, given: { ...from.given, [label]: files }, packageDiagnostics }, warnings: redefined(before, pkg) };
}

/**
 * New versions of the packages of a set that have drafts, all or none: refused, every package that does not load is
 * said. `set` is null when no draft changes a file. `fix` is what to advise if the Program does not build on the set,
 * naming the packages that still do not load.
 * @param {PackageSet} from @param {readonly PackageDraft[]} drafts @param {LoadEnv} env
 * @returns {Promise<{ ok: true, set: PackageSet | null, warnings: EditorDiagnostic[], fix: string } | { ok: false, diagnostics: EditorDiagnostic[] }>}
 */
export async function editPackages(from, drafts, env) {
  let set = from;
  /** @type {EditorDiagnostic[]} */
  const warnings = [];
  /** @type {EditorDiagnostic[]} */
  const refused = [];
  for (const label of new Set(drafts.map((d) => d.label))) {
    const made = await editPackage(set, label, drafts.filter((d) => d.label === label), env);
    if (!made.ok) refused.push(...made.diagnostics);
    else { warnings.push(...made.warnings); set = made.set ?? set; }
  }
  if (refused.length) return { ok: false, diagnostics: refused };
  const unloaded = Object.keys(set.given).filter((l) => !set.packages.some((p) => p.label === l));
  const fix = unloaded.length
    ? `package ${unloaded.join(", ")} does not load either: draft its fix too, and put every draft in force in one step (Apply all)`
    : "correct the draft and Apply it again; a change that needs another file's can be drafted there too and applied with it in one step (Apply all)";
  return { ok: true, set: set === from ? null : set, warnings, fix };
}

/**
 * The files that differ between two versions of the packages, the manifests apart, as `<label> (<path>, …)`.
 * @param {Loaded["given"]} was @param {Loaded["given"]} now @returns {string[]}
 */
export function changedFiles(was, now) {
  return Object.keys(now).filter((label) => now[label] !== was[label])
    .map((label) => `${label} (${Object.keys(now[label]).filter((p) => p !== MANIFEST_PATH && now[label][p] !== was[label]?.[p]).join(", ")})`);
}

/**
 * A package as one file, the bundle an upload reads (kit/package's `writeBundle`), dotfiles left out; null for a label
 * the load was not given.
 * @param {Pick<Loaded, "given">} loaded @param {string} label
 * @returns {{ name: string, type: string, bytes: Uint8Array } | null}
 */
export function packageBundle(loaded, label) {
  if (!Object.hasOwn(loaded.given, label)) return null;
  const files = Object.fromEntries(Object.entries(loaded.given[label]).filter(([p]) => isPackagePath(p) && !isDotPath(p)).map(([p, c]) => [p, textOf(c) ?? c]));
  return { name: `${label}.bundle.json`, type: "application/json", bytes: new TextEncoder().encode(writeBundle(files)) };
}
