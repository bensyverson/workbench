// `node scripts/pkg/notices.js <workbench file or folder>`: the notices report of the packages it is made of.
// A thin CLI over kit/package's noticesOf; which packages a workbench file needs is what it imports or re-exports.

import { readFileSync, statSync } from "node:fs";
import { dirname, join, resolve, basename } from "node:path";
import { pathToFileURL } from "node:url";
import { formatNotices, noticesOf, scanImports, textOf, MANIFEST_PATH } from "../../kit/package/index.js";
import { parseModule } from "../../kit/parse/module.js";
import { readPackageFolder, PackageDirError } from "./dir.js";
import { EXIT, fail, linesOf } from "./exit.js";

const WORKBENCH = "workbench.js";

const PRIMER = `usage: node scripts/pkg/notices.js <workbench file or folder> [--json]

Reports, for each package the workbench imports: name, version, license, where it arrived from ("origin"), whether
it was modified since, terms that bear on its use (share-alike, noncommercial, no derivatives), warnings, and the
license texts. A folder is its ${WORKBENCH}; a package's folder is that package alone.
It writes nothing: redirect it to keep a notices file. It computes no license for the workbench.

example: node scripts/pkg/notices.js <workbench folder> > NOTICES.txt

Exit 0: reported (warnings are part of the report). 2: bad invocation.
4: the workbench file or one of its packages cannot be read, and then nothing is reported.`;

/** @typedef {{ label: string, dir: string }} Found */

/** A target whose packages cannot all be named. */
class Unreadable extends Error {
  /** @param {string} message @param {string} fix */
  constructor(message, fix) { super(message); this.fix = fix; }
}

/** The package folders beside a workbench file, in the order it imports them. @param {string} file @returns {Found[]} */
function beside(file) {
  const text = textOf(new Uint8Array(readFileSync(file)));
  if (text === null) throw new Unreadable(`${file} is not UTF-8 text`, "give a workbench file");
  try { parseModule(text); } catch (e) { throw new Unreadable(`${file} does not parse as a module (${/** @type {Error} */ (e).message})`, "give a workbench file that loads"); }
  // re-exports too: a page given the package loads one the file only re-exports from
  const named = [...new Set(scanImports(file, text, [], { bare: [] }).imports.map((i) => i.specifier).filter((s) => !s.startsWith("kit/")))];
  const odd = named.filter((n) => n.startsWith(".") || n.includes("/"));
  if (odd.length) throw new Unreadable(`${file} imports ${odd.map((n) => `"${n}"`).join(", ")}, which names no package folder`, `a workbench file imports "kit/workbench" and its packages by folder name`);
  return named.map((label) => ({ label, dir: join(dirname(file), label) }));
}

/** @param {string} target @returns {Found[]} */
function packagesAt(target) {
  const st = statSync(target, { throwIfNoEntry: false });
  if (!st) throw new Unreadable(`${target} does not exist`, "give a workbench file, its folder, or a package's folder");
  if (!st.isDirectory()) return beside(target);
  if (statSync(join(target, MANIFEST_PATH), { throwIfNoEntry: false })) return [{ label: basename(resolve(target)), dir: target }];
  const file = join(target, WORKBENCH);
  if (!statSync(file, { throwIfNoEntry: false })) throw new Unreadable(`${target} holds neither ${WORKBENCH} nor ${MANIFEST_PATH}`, "give a workbench file, its folder, or a package's folder");
  return beside(file);
}

/** @param {string} target @param {boolean} json @returns {Promise<number>} */
async function report(target, json) {
  /** @type {{ label: string, files: Record<string, string | Uint8Array> }[]} */
  const packages = [];
  /** @type {string[]} */
  const unread = [];
  for (const { label, dir } of packagesAt(target)) {
    try { packages.push({ label, files: readPackageFolder(dir) }); } catch (e) {
      if (!(e instanceof PackageDirError)) throw e;
      unread.push(`${label}: ${e.message}\n  fix: put the package's folder, with its ${MANIFEST_PATH}, beside the workbench file as ${label}/`);
    }
  }
  const notices = await noticesOf(packages);
  if (notices.diagnostics.length) unread.push(linesOf(notices.diagnostics));
  if (unread.length) {
    console.error(`error: no report, as it would leave a package out\n${unread.join("\n")}`);
    return EXIT.target;
  }
  process.stdout.write(json ? `${JSON.stringify(notices, null, 2)}\n` : formatNotices(notices));
  return EXIT.ok;
}

/** @param {string[]} argv @returns {Promise<number>} */
async function main(argv) {
  if (!argv.length || argv.includes("--help") || argv.includes("-h")) { console.log(PRIMER); return EXIT.ok; }
  const targets = argv.filter((a) => a !== "--json");
  if (targets.length !== 1 || targets[0].startsWith("-")) { console.error(`error: give one workbench file or folder, and no flag but --json\n${PRIMER}`); return EXIT.usage; }
  try {
    return await report(targets[0], targets.length < argv.length);
  } catch (e) {
    if (e instanceof Unreadable) return fail(EXIT.target, e.message, e.fix);
    if (/** @type {NodeJS.ErrnoException} */ (e).code) return fail(EXIT.target, /** @type {Error} */ (e).message, "fix what the message names");
    throw e;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) process.exitCode = await main(process.argv.slice(2));
