// `node scripts/pkg/vendor.js <from> <to>`: copies a package folder and records where it came from;
// `--mine <dir>` removes the last such record. A thin CLI over kit/package's origin functions.

import { lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, dirname, join, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";
import { folderSource, isSource, originLine, recordArrival, removeLastOrigin, textOf, MANIFEST_PATH } from "../../kit/package/index.js";
import { KIT_VERSION } from "../../kit/define/version.js";
import { readPackageFolder, replaceFile, PackageDirError } from "./dir.js";
import { EXIT, fail, linesOf } from "./exit.js";

const PRIMER = `usage: node scripts/pkg/vendor.js <from> <to> [--source <text>]
       node scripts/pkg/vendor.js --mine <dir>

A package's "origin" records what it was when it arrived from elsewhere. Editing it later is not recorded:
whether it was modified is derived from the record (scripts/pkg/notices.js).

<from> <to>   copies the package folder <from> (or a link to one; links inside it are not read) to <to>, its files
              unchanged, and appends an origin entry to the copy's ${MANIFEST_PATH} unless it already matches its last one.
              <to> must not exist, or be an empty folder. --source <text> is what to record as the source; the
              default is <from>'s folder name, never its path.
--mine <dir>  marks the package as yours: removes the last origin entry, and only that. Earlier hands' entries stay.
              Each run removes one more. It rewrites ${MANIFEST_PATH} alone. This proves no authorship.

example: node scripts/pkg/vendor.js ../theirs/<package> <workbench>/<package> --source <where you got it>

Exit 0: done. 1: --mine, and there is no origin to remove. 2: bad invocation. 3: <to> is taken.
4: the package is missing, unreadable, or its manifest does not describe its files.`;

/** @typedef {{ mine: string } | { from: string, to: string, source: string | undefined }} Asked */

/** @param {string[]} argv @returns {Asked | string}  a string says what is wrong */
function asked(argv) {
  /** @type {string[]} */
  const rest = [];
  /** @type {Map<string, string>} */
  const flags = new Map();
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--mine" || a === "--source") {
      if (flags.has(a)) return `${a} is given twice`;
      if (i + 1 >= argv.length) return `${a} takes a value`;
      flags.set(a, argv[++i]);
    } else if (a.startsWith("-")) return `unknown flag ${a}`;
    else rest.push(a);
  }
  const mine = flags.get("--mine");
  const source = flags.get("--source");
  // an empty one would resolve to the current folder
  if (mine === "" || rest.includes("")) return "a folder is given as an empty string";
  if (mine !== undefined) return rest.length || source !== undefined ? "--mine takes one folder and nothing else" : { mine };
  if (rest.length !== 2) return "give the folder to copy and where to";
  if (source !== undefined && !isSource(source)) return "--source takes one line that says where the package is from";
  return { from: rest[0], to: rest[1], source };
}

/** Why `to` cannot be copied into, or null when it is free: absent, or an empty folder. @param {string} to */
function taken(to) {
  try {
    const st = lstatSync(to);
    if (st.isSymbolicLink()) return "is a link";
    if (!st.isDirectory()) return "is a file";
    return readdirSync(to).length ? "is a folder with files in it" : null;
  } catch (e) {
    const code = /** @type {NodeJS.ErrnoException} */ (e).code;
    if (code === "ENOENT") return null;
    if (code === "ENOTDIR") return "is under a file";
    throw e;
  }
}

/** `path` with its links followed as far as it exists, as the disk spells it. @param {string} path @returns {string} */
function real(path) {
  try { return realpathSync.native(path); } catch { return dirname(path) === path ? path : join(real(dirname(path)), basename(path)); }
}

/** Writes the package into `to`, replacing nothing; the manifest goes last, so a copy cut short is no package. @param {string} to @param {Record<string, string | Uint8Array>} files */
function write(to, files) {
  mkdirSync(to, { recursive: true });
  for (const path of Object.keys(files).sort((a, b) => Number(a === MANIFEST_PATH) - Number(b === MANIFEST_PATH))) {
    mkdirSync(dirname(join(to, path)), { recursive: true });
    writeFileSync(join(to, path), files[path], { flag: "wx" });
  }
}

/** @param {string} from @param {string} to @param {string | undefined} source @returns {Promise<number>} */
async function vendor(from, to, source) {
  // one spelling for every check and write: lstat follows `link/..` and `link/`, which join() does not
  const dest = resolve(to);
  const occupied = taken(dest);
  if (occupied) return fail(EXIT.conflict, `${to} ${occupied}, and vendor writes over nothing`, "give a folder that does not exist, or an empty one");
  if (`${real(dest)}${sep}`.startsWith(`${real(resolve(from))}${sep}`)) return fail(EXIT.usage, `${to} is inside ${from}, so the copy would become part of the package it copies`, "give a folder outside it");
  let found;
  try { found = readPackageFolder(from); } catch (e) {
    if (!(/** @type {NodeJS.ErrnoException} */ (e).code)) throw e;
    return fail(EXIT.target, `${from} cannot be read, and nothing was written: ${/** @type {Error} */ (e).message}`, "make every file of the package readable");
  }
  const r = await recordArrival(found, { source: source ?? folderSource(resolve(from), homedir()), kitVersion: KIT_VERSION });
  if (!r.files || !r.manifest) {
    console.error(`error: ${from} was not copied: its manifest does not describe its files, so no origin could say what arrived`);
    console.error(linesOf(r.diagnostics));
    return EXIT.target;
  }
  write(dest, r.files);
  const { name, version, license, origin } = r.manifest;
  const last = /** @type {import("../../kit/package/package.js").OriginEntry} */ (origin?.at(-1));
  console.log(`${to}: copied ${name} ${version}, ${Object.keys(r.files).length} files`);
  if (r.appended) console.log(`origin: appended ${originLine(last)}`);
  else {
    console.log(`origin: unchanged, as the package already matches its last origin entry: ${originLine(last)}`);
    if (source !== undefined) console.log("--source was not recorded, since no entry was appended");
  }
  if (license === undefined) console.log("warning: it declares no license, so it is all rights reserved: ask its owner before passing it on");
  if (r.warnings.length) console.log(`warning: this kit cannot load it as it is:\n${linesOf(r.warnings)}`);
  console.log(`next: node scripts/pkg/notices.js <workbench file or folder>`);
  return EXIT.ok;
}

/** `path`'s own stat, or undefined when it cannot be had: reading it then says why. @param {string} path */
function statOfLink(path) {
  try { return lstatSync(path); } catch { return undefined; }
}

/** @param {string} dir @returns {number} */
function mine(dir) {
  const path = join(dir, MANIFEST_PATH);
  // a linked manifest is not part of a package (dir.js), and writing it would change a file elsewhere
  if (statOfLink(path)?.isSymbolicLink()) return fail(EXIT.target, `${path} is a link, and was not changed`, "give a package's folder with its manifest as a file in it");
  let bytes;
  try { bytes = readFileSync(path); } catch (e) { return fail(EXIT.target, `cannot read ${path} (${/** @type {NodeJS.ErrnoException} */ (e).code})`, "give a package's folder"); }
  const text = textOf(bytes);
  if (text === null) return fail(EXIT.target, `${path} is not UTF-8 text`, `save ${MANIFEST_PATH} as UTF-8`);
  const r = removeLastOrigin(text);
  if (r.diagnostics.length) {
    console.error(`error: ${path} was not changed`);
    console.error(linesOf(r.diagnostics));
    return EXIT.target;
  }
  if (r.text === null || !r.removed) return fail(EXIT.no, `${dir} has no origin, so there is nothing to remove`, "nothing to do: its edits are already just edits");
  try { replaceFile(path, r.text); } catch (e) {
    if (!(/** @type {NodeJS.ErrnoException} */ (e).code)) throw e;
    return fail(EXIT.environment, `${path} was not changed: ${/** @type {Error} */ (e).message}`, "make the manifest and its folder writable, then run this again");
  }
  console.log(`${path}: removed the last origin entry: ${originLine(r.removed)}`);
  if (lstatSync(resolve(dir)).isSymbolicLink()) console.log(`${dir} is a link: the folder it names was changed, ${real(resolve(dir))}`);
  console.log(r.remaining ? `${r.remaining} earlier ${r.remaining === 1 ? "entry stays" : "entries stay"}; running this again would remove another hand's record` : "no origin is left: its edits are just edits");
  return EXIT.ok;
}

/** @param {string[]} argv @returns {Promise<number>} */
async function main(argv) {
  if (!argv.length || argv.includes("--help") || argv.includes("-h")) { console.log(PRIMER); return EXIT.ok; }
  const what = asked(argv);
  if (typeof what === "string") { console.error(`error: ${what}\n${PRIMER}`); return EXIT.usage; }
  try {
    return "mine" in what ? mine(what.mine) : await vendor(what.from, what.to, what.source);
  } catch (e) {
    if (e instanceof PackageDirError) return fail(EXIT.target, e.message, "give a package's folder");
    const code = /** @type {NodeJS.ErrnoException} */ (e).code;
    if (code) return fail(EXIT.environment, /** @type {Error} */ (e).message, "fix what the message names; a copy cut short has no manifest, so remove it and run this again");
    throw e;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) process.exitCode = await main(process.argv.slice(2));
