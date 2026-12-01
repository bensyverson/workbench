// A leg's folder: its task and rules, the kit's author documentation laid out as in the repository (so relative links
// hold), the idioms page, the task's scaffold (a package folder and workbench.js), and check.sh and hash.sh.
// `setupLeg(dir, task)` for run.sh and the tests. No agent is started here.
//
// Blindness: a leg is given the kit's documents, the scaffold and nothing that builds the thing it is asked for. No
// reference Program (fixtures/), no oracle, no checker source beyond the command check.sh runs (test/setup.test.js
// asserts it). The kit's page lists are grotesk-trial's: the pages API.md links.

import { chmod, copyFile, cp, mkdir, readFile, readdir, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { KIT_DOCS, PROJECT_DOCS, REPO } from "../grotesk-trial/setup.js";
import { TASK_IDS } from "./checker/spec.js";

const HERE = dirname(fileURLToPath(import.meta.url));

/**
 * @param {string} dir  a directory that does not exist yet, or is empty
 * @param {"p" | "g"} task
 * @param {{ repo?: string }} [o]  the repository to take the documents and tools from (the tests', by default)
 */
export async function setupLeg(dir, task, o = {}) {
  if (!TASK_IDS.includes(task)) throw new Error(`no task ${task}; the tasks are ${TASK_IDS.join(", ")}`);
  const repo = o.repo ?? REPO;
  const put = async (/** @type {string} */ from, /** @type {string} */ to) => { await mkdir(dirname(to), { recursive: true }); await copyFile(from, to); };
  for (const f of KIT_DOCS) await put(join(repo, "kit", f), join(dir, "docs", "kit", f));
  for (const f of (await readdir(join(repo, "kit", "docs"))).filter((n) => n.endsWith(".md"))) await put(join(repo, "kit", "docs", f), join(dir, "docs", "kit", "docs", f));
  for (const f of PROJECT_DOCS) await put(join(repo, "project", f), join(dir, "docs", "project", f));
  const fill = (/** @type {string} */ text) => text.replaceAll("<KIT>", repo).replaceAll("<DIR>", dir);
  await writeFile(join(dir, "task.md"), fill(await readFile(join(HERE, "docs", task, "task.md"), "utf8")));
  await writeFile(join(dir, "rules.md"), fill(await readFile(join(HERE, "docs", "rules.md"), "utf8")));
  await writeFile(join(dir, "docs", "idioms.md"), await readFile(join(HERE, "docs", "idioms.md"), "utf8"));
  await cp(join(HERE, "scaffold", task), dir, { recursive: true });
  await writeFile(join(dir, "check.sh"), `#!/bin/sh
# Checks your folder (workbench.js, the package folder, REPORT.md); exits 1 on a violation. Takes no argument.
STRINGS_TRIAL_LOG=${dir}/log.jsonl exec node ${join(HERE, "check.js")} ${task} ${dir}
`);
  await writeFile(join(dir, "hash.sh"), `#!/bin/sh
# Rewrites a package folder's wb-package.json "files" with every file's hash: ./hash.sh <folder>
exec node ${join(repo, "scripts", "pkg", "hash.js")} "$@"
`);
  await chmod(join(dir, "check.sh"), 0o755);
  await chmod(join(dir, "hash.sh"), 0o755);
}

// `node scripts/strings-trial/setup.js <p|g> <dir>`: for run.sh
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [task, dir] = process.argv.slice(2);
  if (!dir || !TASK_IDS.includes(task)) { console.error("usage: setup.js <p|g> <dir>"); process.exit(2); }
  await setupLeg(dir, /** @type {"p" | "g"} */ (task));
}
