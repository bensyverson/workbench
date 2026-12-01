// The mutation check's tool: a copy of a package's files whose JSON data files hold different numbers, with the
// manifest's hashes made again so the package still loads. A runtime that reads its catalog from the data file gives
// other results for it; one that carries its own table gives the same.

import { hashText, textOf, MANIFEST_PATH } from "../../../kit/package/index.js";

/** How much each number in a data file is scaled by: far from rounding, small enough to stay a plausible index. */
export const SCALE = 1.04;

/** @param {unknown} v @returns {unknown} */
const scaled = (v) => {
  if (typeof v === "number") return Number.isFinite(v) ? v * SCALE : v;
  if (Array.isArray(v)) return v.map(scaled);
  if (v && typeof v === "object") return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, scaled(x)]));
  return v;
};

/** The package's JSON data files: every file but the manifest whose name ends `.json`. @param {Record<string, string | Uint8Array>} files */
export const jsonFiles = (files) => Object.keys(files).filter((p) => p.endsWith(".json") && p !== MANIFEST_PATH);

/**
 * The files with each JSON data file's numbers scaled and the manifest's hashes of them made again.
 * @param {Record<string, string | Uint8Array>} files
 * @returns {Promise<Record<string, string | Uint8Array>>}
 */
export async function mutated(files) {
  const out = { ...files };
  const manifest = JSON.parse(textOf(files[MANIFEST_PATH]) ?? "{}");
  for (const path of jsonFiles(files)) {
    const text = JSON.stringify(scaled(JSON.parse(textOf(files[path]) ?? "null")), null, 2);
    out[path] = text;
    if (manifest.files && Object.hasOwn(manifest.files, path)) manifest.files[path] = await hashText(text);
  }
  out[MANIFEST_PATH] = JSON.stringify(manifest, null, 2);
  return out;
}
