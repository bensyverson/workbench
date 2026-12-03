// The source files of what is loaded: each package's manifest and the files it lists, read from what the load was
// given, so a package that did not load can be read too. Nothing is fetched, and nothing is written.

import { MANIFEST_PATH, textOf } from "../package/index.js";
import { bytesOf, withoutBom } from "../package/content.js";
import { isDotPath } from "../package/paths.js";

/** @import { Loaded } from "./load.js" */
/** @import { PackageFile, PackageFiles, FileRead } from "./types.js" */

/** What a manifest makes of a file, in the order the files are listed. `OTHER`: listed in `files` alone (a data file, a license). */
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
 * every file given is listed.
 * @param {Record<string, string | Uint8Array>} given @param {Record<string, any> | null} manifest
 * @returns {Map<string, PackageFile["role"]>}
 */
function listedIn(given, manifest) {
  const paths = manifest ? Object.keys(object(manifest.files)) : Object.keys(given);
  /** @type {Map<string, PackageFile["role"]>} */
  const roles = new Map(paths.filter((p) => !isDotPath(p)).map((p) => [p, FILE_ROLE.OTHER]));
  /** @param {unknown} path @param {PackageFile["role"]} role */
  const mark = (path, role) => { if (typeof path === "string" && roles.get(path) === FILE_ROLE.OTHER) roles.set(path, role); };
  for (const [key, role] of ENTRIES) mark(object(manifest?.entry)[key], role);
  for (const p of array(manifest?.modules)) mark(p, FILE_ROLE.MODULE);
  for (const p of array(manifest?.lib)) mark(p, FILE_ROLE.LIBRARY);
  for (const p of array(manifest?.examples)) mark(p, FILE_ROLE.EXAMPLE);
  for (const r of array(manifest?.refusals)) mark(object(r).module, FILE_ROLE.REFUSAL);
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
