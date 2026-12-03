// The shape of a manifest's `origin` (README.md, "Origin"), for the manifest check; origin.js is what writes it.

import { isLicenseExpression } from "./license.js";
import { isDotPath, isPackagePath } from "./paths.js";
import { HASH, NAME, SEMVER, isObject } from "./shapes.js";

const KEYS = ["source", "name", "version", "license", "files"];

/** Whether `v` can be recorded as a source: one line that says something. @param {unknown} v @returns {v is string} */
export const isSource = (v) => typeof v === "string" && v.trim() !== "" && !/[\u0000-\u001f\u007f\u2028\u2029]/.test(v);

/**
 * What is wrong with a manifest's `origin` value.
 * @param {unknown} origin @returns {{ message: string, fix: string }[]}
 */
export function originShape(origin) {
  const written = `the kit's tools write "origin" (scripts/pkg/vendor.js)`;
  if (!Array.isArray(origin) || origin.length === 0) return [{ message: `"origin" must be a non-empty array of { ${KEYS.join(", ")} }`, fix: `${written}; a package created here has none, so remove "origin"` }];
  /** @type {{ message: string, fix: string }[]} */
  const out = [];
  origin.forEach((e, i) => {
    const at = `origin[${i}]`;
    const bad = (/** @type {string} */ message) => { out.push({ message, fix: `${written}; restore the entry as it was written, or remove it` }); };
    if (!isObject(e)) return bad(`"${at}" must be an object of ${KEYS.join(", ")}`);
    for (const k of Object.keys(e)) if (!KEYS.includes(k)) bad(`"${at}" has an unknown key "${k}"; an entry takes ${KEYS.join(", ")}`);
    if (!isSource(e.source)) bad(`"${at}.source" must be one line saying where the package was taken from`);
    if (typeof e.name !== "string" || !NAME.test(e.name)) bad(`"${at}.name" must be a package name: lowercase letters and digits, starting with a letter`);
    if (typeof e.version !== "string" || !SEMVER.test(e.version)) bad(`"${at}.version" must be a semantic version`);
    if (e.license !== null && (typeof e.license !== "string" || !isLicenseExpression(e.license))) bad(`"${at}.license" must be an SPDX license expression, or null for a package that declared none`);
    if (!isObject(e.files)) return bad(`"${at}.files" must be an object of path to "sha256-<base64>"`);
    for (const [p, h] of Object.entries(e.files)) {
      if (!isPackagePath(p) || isDotPath(p)) bad(`"${at}.files" lists "${p}", not a path of a package's file`);
      if (typeof h !== "string" || !HASH.test(h)) bad(`"${at}.files" gives "${p}" a hash that is not "sha256-<base64>"`);
    }
  });
  return out;
}
