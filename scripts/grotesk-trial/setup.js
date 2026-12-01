// A leg's folder: its task and rules, the kit's author documentation laid out as in the repository (so relative links
// hold), and check.sh and hash.sh. `setupLeg(dir)` for run.sh and the tests. No agent is started here.
//
// Blindness: a leg is given the kit's documents and nothing that builds the thing it is asked for. No fixture of this
// folder, no document that holds a glyph, a plist or a worked view is copied (test/setup.test.js asserts it).

import { chmod, copyFile, mkdir, readFile, readdir, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
export const REPO = join(HERE, "..", "..");

/** The kit pages a leg gets, relative to kit/: START, API and the pages they send an author to. */
export const KIT_DOCS = Object.freeze([
  "START.md", "API.md", "define/README.md", "define/codes.js", "seam/README.md", "package/README.md", "run/README.md",
  "page/README.md", "page/host/README.md", "view/README.md", "workbench/README.md", "panel/README.md",
]);

/** The project documents API.md links, relative to project/. */
export const PROJECT_DOCS = Object.freeze(["2026-11-29-view-contract-draft.md"]);

/**
 * @param {string} dir  a directory that does not exist yet, or is empty
 * @param {{ repo?: string }} [o]  the repository to take the documents and tools from (the tests', by default)
 */
export async function setupLeg(dir, o = {}) {
  const repo = o.repo ?? REPO;
  const put = async (/** @type {string} */ from, /** @type {string} */ to) => { await mkdir(dirname(to), { recursive: true }); await copyFile(from, to); };
  for (const f of KIT_DOCS) await put(join(repo, "kit", f), join(dir, "docs", "kit", f));
  for (const f of (await readdir(join(repo, "kit", "docs"))).filter((n) => n.endsWith(".md"))) await put(join(repo, "kit", "docs", f), join(dir, "docs", "kit", "docs", f));
  for (const f of PROJECT_DOCS) await put(join(repo, "project", f), join(dir, "docs", "project", f));
  const fill = (/** @type {string} */ text) => text.replaceAll("<KIT>", repo).replaceAll("<DIR>", dir);
  for (const f of ["task.md", "rules.md"]) await writeFile(join(dir, f), fill(await readFile(join(HERE, "docs", f), "utf8")));
  await writeFile(join(dir, "check.sh"), `#!/bin/sh
# Checks your folder (workbench.js, the package folder, REPORT.md); exits 1 on a violation. Takes no argument.
GROTESK_TRIAL_LOG=${dir}/log.jsonl exec node ${join(HERE, "check.js")} ${dir}
`);
  await writeFile(join(dir, "hash.sh"), `#!/bin/sh
# Rewrites a package folder's wb-package.json "files" with every file's hash: ./hash.sh <folder>
exec node ${join(repo, "scripts", "pkg", "hash.js")} "$@"
`);
  await chmod(join(dir, "check.sh"), 0o755);
  await chmod(join(dir, "hash.sh"), 0o755);
}

// `node scripts/grotesk-trial/setup.js <dir>`: for run.sh
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const dir = process.argv[2];
  if (!dir) { console.error("usage: setup.js <dir>"); process.exit(2); }
  await setupLeg(dir);
}
