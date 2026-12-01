// A leg's folder, read and loaded as the page loads it: the package folder, one preset per example, the workbench file.
// The kit decides everything about loading; this only reads files and asks.

import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { ENV } from "../../wb/env.js";
import { readPackageDir } from "../../pkg/dir.js";
import { loadPreset, loadWorkbench, reloadText } from "../../../kit/core/load.js";
import { elementModulePath, MANIFEST_PATH } from "../../../kit/package/index.js";
import { writeBackAll } from "../../../kit/page/index.js";

/** @typedef {import("../../../kit/core/load.js").Loaded} Loaded */

/** The folders of `dir` that hold a package manifest. @param {string} dir */
export function packageFolders(dir) {
  return readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isDirectory() && !e.name.startsWith(".") && e.name !== "docs" && e.name !== "node_modules" && existsSync(join(dir, e.name, MANIFEST_PATH)))
    .map((e) => e.name)
    .sort();
}

/** Whether a path is a readable file. @param {string} path */
export const isFile = (path) => { try { return statSync(path).isFile(); } catch { return false; } };

/** Text of a file, or null. @param {string} path */
export const readText = (path) => (isFile(path) ? readFileSync(path, "utf8") : null);

/**
 * One example built alone as the page builds a preset.
 * @typedef {{ path: string, loaded: Loaded, record: any, text: string, part: string, errors: string[] }} Example
 */

/**
 * The part that holds the leg's Program: the first with params, since a workbench with a Control on an Event input has
 * a generated page part ahead of it, whose record is only its name. Else the first part.
 * @param {{ composed?: any }} loaded @returns {any}
 */
export const programPart = (loaded) => {
  const parts = loaded.composed?.parts ?? [];
  return parts.find((/** @type {any} */ p) => p?.record?.params) ?? parts[0];
};

/**
 * The loaded package, and a way to build its examples and edit them as a Control's release does.
 * @param {string} dir @param {string} label the package folder's name
 */
export async function openPackage(dir, label) {
  const files = readPackageDir(join(dir, label));
  /** @type {any} */
  let manifest = null;
  try { manifest = JSON.parse(String(files[MANIFEST_PATH])); } catch { /* the kit says so */ }
  const name = typeof manifest?.name === "string" ? manifest.name : label;
  /** @type {Map<string, Promise<Example>>} */
  const cache = new Map();
  /** @param {Loaded} loaded @param {string} path @returns {Example} */
  const exampleOf = (loaded, path) => {
    const part = programPart(loaded);
    const record = part?.record ?? null;
    const errors = loaded.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`);
    return { path, loaded, record, text: loaded.source, part: part?.name ?? "", errors };
  };
  /** @param {string} path */
  const example = (path) => {
    let got = cache.get(path);
    if (!got) { got = loadPreset({ packages: { [label]: files }, package: name, example: path }, ENV).then((l) => exampleOf(l, path)); cache.set(path, got); }
    return got;
  };
  /**
   * An example with `edits` (`{ to, value }`) written back into its text, as a Control's commit does, and built again.
   * @param {Example} base @param {Array<{ to: string, value: unknown }>} edits
   * @returns {Promise<{ ok: true, example: Example } | { ok: false, why: string }>}
   */
  const edited = async (base, edits) => {
    if (!base.record) return { ok: false, why: "the example did not build" };
    const written = writeBackAll(base.text, base.record, edits, { name: base.loaded.sourceName, urls: base.loaded.textUrls });
    if (!written.ok) return { ok: false, why: `${written.code}: ${written.message}` };
    const again = await reloadText(base.loaded, written.text, ENV);
    const made = exampleOf(again, base.path);
    return made.record ? { ok: true, example: made } : { ok: false, why: made.errors.join("; ") || "the edited text did not build" };
  };
  /**
   * A module of the package, imported as the host imports it.
   * @param {Example} any an example's Loaded, which holds the package's urls @param {string} path
   */
  const moduleOf = (any, path) => {
    const url = any.loaded.packages.find((p) => p.name === name)?.urls.get(path);
    return url === undefined ? Promise.resolve(null) : ENV.importUrl(url);
  };
  return { label, name, files, manifest, example, edited, moduleOf };
}

/**
 * The workbench file, loaded with the package.
 * @param {string} dir @param {string} label @param {Record<string, string | Uint8Array>} files
 */
export async function openGlue(dir, label, files) {
  const text = readText(join(dir, "workbench.js"));
  if (text === null) return { text: null, loaded: null };
  return { text, loaded: await loadWorkbench({ packages: { [label]: files }, glue: { path: "workbench.js", text } }, ENV) };
}

/** A UI module's package path, as the loader finds it. @param {Record<string, string | Uint8Array>} files @param {string} module */
export const modulePath = (files, module) => elementModulePath(files, module).path;
