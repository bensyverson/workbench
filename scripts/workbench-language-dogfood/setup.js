// Sets up one leg of the workbench language dogfood: node setup.js <leg dir> <studio | press | gauge>
// Writes the leg's folder and, beside it, a snapshot of the parser and the check (<leg dir>.kit), which is what
// check.sh runs: a leg is given no file of the repository it could learn the design from.

import { chmodSync, cpSync, existsSync, mkdirSync, readdirSync, realpathSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import * as define from "../../kit/define/index.js";
import { TASKS } from "./tasks.js";
import { reference } from "./references.js";

const HERE = fileURLToPath(new URL(".", import.meta.url));
const REPO = resolve(HERE, "../..");

/** The kit's pages a leg reads, beside every page of kit/docs, laid out as in the repository so links between them hold. */
export const PAGES = ["START.md", "API.md", "define/README.md", "seam/README.md", "view/README.md"];

/** @param {string} at  the leg's folder, which must not exist @param {keyof typeof TASKS} name */
export async function setupLeg(at, name) {
  const task = TASKS[name];
  mkdirSync(dirname(at), { recursive: true });
  const dir = join(realpathSync(dirname(at)), basename(at));
  const kit = `${dir}.kit`;
  for (const d of [dir, kit]) if (existsSync(d)) throw new Error(`${d} exists; give a fresh directory`);
  mkdirSync(join(dir, "docs/kit/docs"), { recursive: true });
  for (const page of PAGES) {
    mkdirSync(join(dir, "docs/kit", page, ".."), { recursive: true });
    cpSync(join(REPO, "kit", page), join(dir, "docs/kit", page));
  }
  for (const f of readdirSync(join(REPO, "kit/docs"))) cpSync(join(REPO, "kit/docs", f), join(dir, "docs/kit/docs", f));
  for (const f of ["draft-api.md", "rules.md"]) cpSync(join(HERE, f), join(dir, f));
  cpSync(join(HERE, "tasks", `${name}.md`), join(dir, "task.md"));
  if (task.packages.length) {
    mkdirSync(join(dir, "refs"));
    for (const p of task.packages) writeFileSync(join(dir, "refs", `${p}.md`), await reference(p));
  }

  const here = join(kit, "scripts/workbench-language-dogfood");
  mkdirSync(here, { recursive: true });
  for (const d of ["parse", "vendor"]) cpSync(join(REPO, "kit", d), join(kit, "kit", d), { recursive: true, filter: (src) => !src.endsWith("/test") });
  for (const f of ["check.js", "tasks.js"]) cpSync(join(HERE, f), join(here, f));
  writeFileSync(join(here, "leg.json"), `${JSON.stringify({ task: name, defineNames: Object.keys(define) })}\n`);
  writeFileSync(join(kit, "package.json"), `{ "type": "module" }\n`);
  writeFileSync(join(dir, "check.sh"), `#!/bin/sh\n# Reads the files in your folder and reports what the rules and draft-api.md forbid. It runs nothing of yours.\nWBLANG_TRIAL_LOG='${dir}/log.jsonl' exec node '${here}/check.js' '${dir}'\n`);
  chmodSync(join(dir, "check.sh"), 0o755);
  return { dir, kit };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [dir, name] = process.argv.slice(2);
  if (!dir?.startsWith("/") || !Object.hasOwn(TASKS, name ?? "")) {
    console.error("usage: node setup.js <fresh absolute leg dir> <studio | press | gauge>");
    process.exitCode = 2;
  } else console.log((await setupLeg(dir, /** @type {keyof typeof TASKS} */ (name))).dir);
}
