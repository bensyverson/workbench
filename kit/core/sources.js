// Where a workbench's files come from: the URL query, a fetch of each package's listed files, and an upload (a folder
// or a bundle). Each returns the `{ path: text | bytes }` maps kit/package works on, plus a host diagnostic for
// anything it could not get. A fetched or uploaded file is its bytes, as they came: kit/package's `textOf` decides
// what is text (it keeps a BOM, and refuses bad UTF-8 where a default TextDecoder would replace it), and a file's
// hash is over those bytes.

import { readBundle, scanImports, textOf, MANIFEST_PATH } from "../package/index.js";
import { withoutBom } from "../package/content.js";
import { isPackagePath } from "../package/paths.js";
import { listedDiagnostic } from "./diagnostics.js";

/** @import { ListedDiagnostic } from "./types.js" */
/** @typedef {Record<string, string | Uint8Array>} Files */

/** A file's content as the host holds it: its bytes. @param {string} _path @param {ArrayBuffer} buffer @returns {Uint8Array} */
export const contentOf = (_path, buffer) => new Uint8Array(buffer);

/**
 * A workbench file from its bytes, read as kit/package reads a module (`textOf`): bad UTF-8 is a diagnostic.
 * @param {string} path @param {string | Uint8Array} bytes
 * @returns {{ glue: { path: string, text: string } | null, diagnostics: ListedDiagnostic[] }}
 */
export function glueOf(path, bytes) {
  const text = textOf(bytes);
  if (text === null) return { glue: null, diagnostics: [listedDiagnostic("file", { code: "LOAD", severity: "error", message: `${path} is not UTF-8 text` })] };
  return { glue: { path, text }, diagnostics: [] };
}

/**
 * The workbench the URL asks for: `?workbench=<file path>&packages=<dir>,<dir>&preset=<package>/<example>`.
 * @param {string} search
 * @returns {{ workbench: string | null, packages: string[], preset: string | null }}
 */
export function parseQuery(search) {
  const q = new URLSearchParams(search);
  const list = (q.get("packages") ?? "").split(",").map((s) => s.trim()).filter(Boolean);
  return { workbench: q.get("workbench"), packages: list, preset: q.get("preset") };
}

/**
 * What a workbench file imports or re-exports from, each specifier once in the order first named, `kit/…` aside. A file
 * that does not parse names none: loading reports it.
 * @param {string} text @returns {string[]}
 */
export function importedSpecifiers(text) {
  const { imports } = scanImports("workbench.js", text, [], { bare: [] });
  return [...new Set(imports.map((i) => i.specifier).filter((s) => !s.startsWith("kit/")))];
}

/**
 * The package folders beside a workbench file that it needs, which are the ones read or fetched when none are listed:
 * its specifiers that are a name. A path or a URL (anything `new URL` could take elsewhere) names none.
 * @param {string} text @returns {string[]}
 */
export const importedPackages = (text) => importedSpecifiers(text).filter((s) => isPackagePath(s) && !s.startsWith(".") && !s.includes("/"));

/** `dir`'s last segment: a package's label. @param {string} url */
export const labelOf = (url) => url.replace(/\/+$/, "").split("/").pop() ?? url;

/**
 * Fetches `<dir>/wb-package.json`, then each file it lists. A file that cannot be had is a diagnostic and the package
 * is still returned, so kit/package then also reports it (K004).
 * @param {string} dir  an absolute URL @param {(url: string) => Promise<Response>} fetchFn
 * @returns {Promise<{ label: string, files: Files, diagnostics: ListedDiagnostic[] }>}
 */
export async function fetchPackage(dir, fetchFn) {
  const label = labelOf(dir);
  const base = dir.replace(/\/+$/, "") + "/";
  /** @type {Files} */
  const files = {};
  /** @type {ListedDiagnostic[]} */
  const diagnostics = [];
  /** @param {string} path */
  const get = async (path) => {
    try {
      const r = await fetchFn(base + path);
      if (!r.ok) throw new Error(`HTTP ${r.status}`);
      files[path] = contentOf(path, await r.arrayBuffer());
    } catch (e) { diagnostics.push(listedDiagnostic(`package ${label}`, { code: "LOAD", severity: "error", message: `could not fetch ${base}${path}: ${e instanceof Error ? e.message : e}` })); }
  };
  await get(MANIFEST_PATH);
  /** @type {string[]} */
  let listed = [];
  try { listed = Object.keys(JSON.parse(withoutBom(textOf(files[MANIFEST_PATH] ?? "") ?? "")).files ?? {}); } catch { /* kit/package reports the manifest */ }
  // only a path kit/package accepts is fetched (one that climbs out, or names another host, never is); it reports the rest (K002)
  await Promise.all(listed.filter((p) => p !== MANIFEST_PATH && isPackagePath(p)).map(get));
  return { label, files, diagnostics };
}

/**
 * Fetches a workbench file's text. @param {string} url @param {(url: string) => Promise<Response>} fetchFn
 * @returns {Promise<{ glue: { path: string, text: string } | null, diagnostics: ListedDiagnostic[] }>}
 */
export async function fetchGlue(url, fetchFn) {
  try {
    const r = await fetchFn(url);
    if (!r.ok) throw new Error(`HTTP ${r.status}`);
    return glueOf(labelOf(url), new Uint8Array(await r.arrayBuffer()));
  } catch (e) { return { glue: null, diagnostics: [listedDiagnostic("file", { code: "LOAD", severity: "error", message: `could not fetch ${url}: ${e instanceof Error ? e.message : e}` })] }; }
}

/**
 * An uploaded folder's files grouped into packages (each folder holding a `wb-package.json`) and the workbench file: the
 * `.js` files outside every package, `workbench.js` when there are several.
 * @param {{ path: string, content: string | Uint8Array }[]} entries  paths as a folder picker gives them (`root/maze/wb-package.json`)
 * @returns {{ packages: Record<string, Files>, glue: { path: string, text: string } | null, glues: string[], diagnostics: ListedDiagnostic[] }}
 */
export function groupUpload(entries) {
  const live = entries.filter((e) => !e.path.split("/").some((s) => s.startsWith(".")));
  const roots = live.filter((e) => e.path === MANIFEST_PATH || e.path.endsWith(`/${MANIFEST_PATH}`)).map((e) => e.path.slice(0, e.path.length - MANIFEST_PATH.length));
  /** @type {Record<string, Files>} */
  const packages = {};
  for (const root of roots) {
    const label = labelOf(root) || "package";
    packages[label] = Object.fromEntries(live.filter((e) => e.path.startsWith(root)).map((e) => [e.path.slice(root.length), e.content]));
  }
  const loose = live.filter((e) => e.path.endsWith(".js") && !roots.some((r) => e.path.startsWith(r)));
  const chosen = loose.length === 1 ? loose[0] : loose.find((e) => labelOf(e.path) === "workbench.js") ?? null;
  return {
    packages,
    ...(chosen ? glueOf(labelOf(chosen.path), chosen.content) : { glue: null, diagnostics: [] }),
    glues: loose.map((e) => e.path),
  };
}

/**
 * A bundle file's package: kit/package's `readBundle`, labeled by its manifest's name.
 * @param {string} text
 * @returns {{ label: string, files: Files | null, diagnostics: ListedDiagnostic[] }}
 */
export function packageFromBundle(text) {
  const r = readBundle(text);
  if (!r.files) return { label: "bundle", files: null, diagnostics: r.diagnostics.map((d) => listedDiagnostic("bundle", d)) };
  let label = "bundle";
  try { label = JSON.parse(textOf(r.files[MANIFEST_PATH] ?? "") ?? "").name ?? label; } catch { /* the load reports it */ }
  return { label, files: r.files, diagnostics: [] };
}
