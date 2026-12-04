// Reads a package folder into the { path: text | bytes } map kit/package works on (the Node side of "files the host holds"); a file that is not UTF-8, such as a PNG, is read as bytes.

import { randomUUID } from "node:crypto";
import { accessSync, chmodSync, constants, readdirSync, readFileSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { hashText, textOf, MANIFEST_PATH } from "../../kit/package/index.js";

/** A folder that is missing, or has no readable manifest. */
export class PackageDirError extends Error {}

/**
 * Every file under `dir` except dotfiles (a path part starting with `.`), as { path: text | bytes }, paths sorted.
 * @param {string} dir
 * @returns {Record<string, string | Uint8Array>}
 */
export function readPackageDir(dir) {
  let st;
  try { st = statSync(dir); } catch { throw new PackageDirError(`${dir} does not exist`); }
  if (!st.isDirectory()) throw new PackageDirError(`${dir} is not a directory`);
  /** @type {string[]} */
  const paths = [];
  /** @param {string} rel */
  const walk = (rel) => {
    for (const e of readdirSync(join(dir, rel), { withFileTypes: true })) {
      if (e.name.startsWith(".")) continue;
      const p = rel ? `${rel}/${e.name}` : e.name;
      if (e.isDirectory()) walk(p);
      else if (e.isFile()) paths.push(p);
    }
  };
  walk("");
  return Object.fromEntries(paths.sort().map((p) => [p, readContent(join(dir, p))]));
}

/**
 * readPackageDir of a package's own folder: one with no manifest is refused before it is walked.
 * @param {string} dir
 */
export function readPackageFolder(dir) {
  if (statSync(dir, { throwIfNoEntry: false })?.isDirectory() && !statSync(join(dir, MANIFEST_PATH), { throwIfNoEntry: false })?.isFile()) {
    throw new PackageDirError(`${dir} has no ${MANIFEST_PATH}`);
  }
  return readPackageDir(dir);
}

/** A file's text when its bytes are valid UTF-8, else its bytes (a PNG). @param {string} path @returns {string | Uint8Array} */
function readContent(path) {
  const bytes = new Uint8Array(readFileSync(path));
  return textOf(bytes) ?? bytes;
}

/**
 * Rewrites `<dir>/wb-package.json`'s `files` with every file under `dir`, sorted, each hashed; every other field is kept.
 * The manifest is replaced in one step (replaceFile), whose errors are the file system's.
 * @param {string} dir
 * @returns {Promise<number>} how many files it hashed
 */
export async function hashDir(dir) {
  const files = readPackageDir(dir);
  const path = join(dir, MANIFEST_PATH);
  /** @type {any} */
  let manifest;
  try { manifest = JSON.parse(readFileSync(path, "utf8")); } catch (e) {
    const missing = /** @type {NodeJS.ErrnoException} */ (e).code === "ENOENT";
    throw new PackageDirError(missing ? `${path} does not exist; write one with name, version, kit and entry, then run this again` : `${path} is not valid JSON (${/** @type {Error} */ (e).message})`);
  }
  if (typeof manifest !== "object" || manifest === null || Array.isArray(manifest)) throw new PackageDirError(`${path} is not a JSON object`);
  /** @type {Record<string, string>} */
  const hashes = {};
  for (const [p, t] of Object.entries(files)) if (p !== MANIFEST_PATH) hashes[p] = await hashText(t);
  manifest.files = hashes;
  // a manifest that is a link stays one: the file it names is the one replaced
  replaceFile(realpathSync(path), JSON.stringify(manifest, null, 2) + "\n");
  return Object.keys(hashes).length;
}

/**
 * Puts `text` in the file at `path` in one step, keeping its mode: it is written beside it, as a dotfile (no part of a
 * package), and renamed over it, so a run cut short leaves the old file whole. A file that may not be written is not.
 * @param {string} path @param {string} text
 */
export function replaceFile(path, text) {
  accessSync(path, constants.W_OK);
  const next = join(dirname(path), `.${basename(path)}.${randomUUID()}`);
  const mode = statSync(path).mode & 0o7777;
  try {
    writeFileSync(next, text, { flag: "wx", mode });
    // the mode given at creation is cut by the umask
    chmodSync(next, mode);
    renameSync(next, path);
  } finally {
    rmSync(next, { force: true });
  }
}
