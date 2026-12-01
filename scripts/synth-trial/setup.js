// Lays out one leg's folder: the task and rules, the kit's author documentation as it is in the repository (so the
// relative links hold), and the three tools. No worked example of what the leg builds goes in: no file of examples/,
// of a package fixture or of this trial's reference leg (test/setup.test.js holds the folder to that).
// `node scripts/synth-trial/setup.js <dir>` for the launcher; `setupLeg` for the tests.

import { chmodSync, copyFileSync, existsSync, mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
export const REPO = resolve(HERE, "../..");

/** The kit's pages a leg reads, beside docs/*.md: what START.md and API.md link to, and the pages those link to for views and actions. */
export const KIT_PAGES = Object.freeze([
  "START.md", "API.md", "define/README.md", "define/codes.js", "seam/README.md", "package/README.md", "run/README.md",
  "workbench/README.md", "panel/README.md", "view/README.md", "page/README.md", "page/host/README.md",
]);

/** The project documents API.md links to. */
export const PROJECT_PAGES = Object.freeze(["2026-11-29-view-contract-draft.md"]);

/** @param {string} from @param {string} to */
function copy(from, to) {
  mkdirSync(dirname(to), { recursive: true });
  copyFileSync(from, to);
}

/**
 * @param {string} dir a fresh, absolute folder
 * @returns {string} the folder
 */
export function setupLeg(dir) {
  if (!isAbsolute(dir)) throw new Error(`${dir} is not absolute`);
  if (existsSync(dir)) throw new Error(`${dir} exists; give a fresh directory`);
  mkdirSync(dir, { recursive: true });
  for (const f of KIT_PAGES) copy(join(REPO, "kit", f), join(dir, "docs/kit", f));
  for (const f of readdirSync(join(REPO, "kit/docs"))) if (f.endsWith(".md")) copy(join(REPO, "kit/docs", f), join(dir, "docs/kit/docs", f));
  for (const f of PROJECT_PAGES) copy(join(REPO, "project", f), join(dir, "docs/project", f));
  copy(join(HERE, "docs/task.md"), join(dir, "task.md"));
  copy(join(HERE, "docs/rules.md"), join(dir, "rules.md"));
  const tools = /** @type {const} */ ([
    ["check.sh", `#!/bin/sh\n# Checks your folder (the package folder, workbench.js and REPORT.md); exits 1 on a violation. Takes no argument.\nSYNTH_TRIAL_LOG=${dir}/log.jsonl exec node ${HERE}/check.js ${dir}\n`],
    ["hash.sh", `#!/bin/sh\n# Rewrites a package folder's wb-package.json "files" with every file's hash: ./hash.sh <folder>\nexec node ${REPO}/scripts/pkg/hash.js "$@"\n`],
    ["wb.sh", `#!/bin/sh\n# The kit's wb command (docs call it <kit>/scripts/wb/wb.js): ./wb.sh check <target>, ./wb.sh run workbench.js --state, ./wb.sh show <target>\nexec node ${REPO}/scripts/wb/wb.js "$@"\n`],
  ]);
  for (const [name, text] of tools) { writeFileSync(join(dir, name), text); chmodSync(join(dir, name), 0o755); }
  return dir;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try { console.log(setupLeg(process.argv[2] ?? "")); } catch (e) { console.error(`setup.js: ${e instanceof Error ? e.message : String(e)}`); process.exitCode = 2; }
}
