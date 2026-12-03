// A manifest's `origin`: what a package was when it arrived from elsewhere, one entry for each pair of hands, oldest
// first. The kit writes it on arrival and never per edit; "modified" is derived from it. It records what the kit saw
// and proves nothing about who made a package. No Node built-ins: a page's import is an arrival too.

import { checkPackage } from "./check.js";
import { textOf, withoutBom } from "./content.js";
import { hashText } from "./hash.js";
import { checkManifest, MANIFEST_PATH } from "./manifest.js";
import { isSource } from "./origin-shape.js";
import { isDotPath } from "./paths.js";

const FIELDS = /** @type {const} */ (["name", "version", "license"]);
/** What checkPackage may report of a package that is still copied: its manifest describes its files all the same. */
const ARRIVES_WITH = ["K003", "K007"];

/**
 * The source to record when none is given: the folder's own name. Never its path, which may name a person, and not
 * the home folder's name, which usually is one.
 * @param {string} folder  an absolute path @param {string} home  the home folder's absolute path
 */
export function folderSource(folder, home) {
  const trim = (/** @type {string} */ p) => p.replace(/[\\/]+$/, "");
  const name = trim(folder).split(/[\\/]/).pop();
  // a disk may take any case of the home folder's path for it
  return trim(folder).toLowerCase() === trim(home).toLowerCase() || !isSource(name) ? "a local folder" : name;
}

/** The files of a package that its manifest lists hashes of: all but the manifest and dotfiles. @param {import("./package.js").PackageFiles} files */
export async function fileHashes(files) {
  const paths = Object.keys(files).filter((p) => p !== MANIFEST_PATH && !isDotPath(p)).sort();
  return Object.fromEntries(await Promise.all(paths.map(async (p) => /** @type {const} */ ([p, await hashText(files[p])]))));
}

/**
 * How two { path: hash } maps differ, from `was` to `now`.
 * @param {Record<string, string>} was @param {Record<string, string>} now
 */
export function hashChanges(was, now) {
  const has = Object.hasOwn;
  return {
    changed: Object.keys(now).filter((p) => has(was, p) && was[p] !== now[p]).sort(),
    added: Object.keys(now).filter((p) => !has(was, p)).sort(),
    removed: Object.keys(was).filter((p) => !has(now, p)).sort(),
  };
}

/**
 * How a package differs from what last arrived: its name, version, license and files, and nothing else of the
 * manifest. Null for a package with no origin, which has nothing to differ from.
 * @param {import("./package.js").Manifest} manifest
 * @param {Record<string, string>} [hashes]  the files' hashes as they are now; the manifest's `files` when not given
 * @returns {import("./package.js").OriginChanges | null}
 */
export function originChanges(manifest, hashes = manifest.files) {
  const last = manifest.origin?.at(-1);
  if (!last) return null;
  const fields = FIELDS.filter((k) => (manifest[k] ?? null) !== last[k]);
  const files = hashChanges(last.files, hashes);
  return { modified: fields.length + files.changed.length + files.added.length + files.removed.length > 0, fields, ...files };
}

/** A manifest's text with `edit` applied to its object; every other value and the keys' order are kept. @param {string} text @param {(m: any) => void} edit */
function rewrite(text, edit) {
  const m = JSON.parse(withoutBom(text));
  edit(m);
  return `${text.startsWith("\ufeff") ? "\ufeff" : ""}${JSON.stringify(m, null, 2)}\n`;
}

/**
 * A package arriving from elsewhere: its files unchanged, with an origin entry appended to the manifest unless it
 * already matches its last one. A package whose manifest does not describe its files is refused (`files` null), since
 * an entry would not say what arrived. One this kit cannot load for another reason arrives, with `warnings`.
 * @param {import("./package.js").PackageFiles} allFiles
 * @param {{ source: string, kitVersion: string }} options  `source`: where the package is taken from, one line
 * @returns {Promise<import("./package.js").Arrival>}
 */
export async function recordArrival(allFiles, { source, kitVersion }) {
  if (!isSource(source)) throw new TypeError(`a source must be one line that says something, got ${JSON.stringify(source)}`);
  const { manifest, diagnostics } = await checkPackage(allFiles, { kitVersion });
  const refused = diagnostics.filter((d) => !ARRIVES_WITH.includes(d.code));
  const warnings = diagnostics.filter((d) => ARRIVES_WITH.includes(d.code));
  if (!manifest || refused.length) return { files: null, manifest, appended: null, diagnostics: refused, warnings };
  const files = Object.fromEntries(Object.entries(allFiles).filter(([p]) => !isDotPath(p)));
  if (originChanges(manifest)?.modified === false) return { files, manifest, appended: null, diagnostics: [], warnings };
  /** @type {import("./package.js").OriginEntry} */
  const entry = { source, name: manifest.name, version: manifest.version, license: manifest.license ?? null, files: { ...manifest.files } };
  const origin = [...(manifest.origin ?? []), entry];
  const text = rewrite(/** @type {string} */ (textOf(files[MANIFEST_PATH])), (m) => { m.origin = origin; });
  return { files: { ...files, [MANIFEST_PATH]: text }, manifest: { ...manifest, origin }, appended: entry, diagnostics: [], warnings };
}

/**
 * A person marking a package as theirs: its manifest without the last origin entry (without `origin` when that was
 * the only one). What earlier hands recorded stays. `text` is null when there is nothing to write.
 * @param {string} manifestText
 * @returns {{ text: string | null, removed: import("./package.js").OriginEntry | null, remaining: number, diagnostics: import("./package.js").PackageDiagnostic[] }}
 */
export function removeLastOrigin(manifestText) {
  const { manifest, diagnostics } = checkManifest(manifestText);
  const removed = manifest?.origin?.at(-1) ?? null;
  if (!manifest?.origin || !removed) return { text: null, removed: null, remaining: 0, diagnostics };
  const remaining = manifest.origin.length - 1;
  const text = rewrite(manifestText, (m) => { if (remaining) m.origin.pop(); else delete m.origin; });
  return { text, removed, remaining, diagnostics };
}
