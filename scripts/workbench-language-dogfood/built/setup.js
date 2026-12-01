// Sets up one built leg of the workbench language dogfood: node setup.js <leg dir> <studio | press | gauge>
// Writes the leg's folder and, beside it, a snapshot of the kit, its tools and the check (<leg dir>.kit) with no
// tests, examples, project documents, reference solutions or other tasks in it, which is what check.sh runs.

import { chmodSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { TASKS, FROM_HOLDER } from "./tasks.js";

const HERE = fileURLToPath(new URL(".", import.meta.url));
const REPO = resolve(HERE, "../../..");

/** The kit's pages a leg reads, beside every page of kit/docs, laid out as in the repository so links between them hold. */
export const PAGES = ["START.md", "API.md", "glossary.md", "define/README.md", "workbench/README.md", "workbench/record.md", "package/README.md", "run/README.md", "seam/README.md", "view/README.md"];

const LEFT_OUT = new Set(["test", "prerelease", "fixtures", "dialects", "examples", "runs"]);
const noTests = (/** @type {string} */ src) => !LEFT_OUT.has(basename(src));
const TOOLS = ["wb", "pkg", "pkg-trial/checker", "pkg-trial/check.js", "ui-trial/checker", "define-trial/checker"];

/** Where a given package is in the repository. @param {string} name */
export const packageDir = (name) => (FROM_HOLDER.includes(name) ? join(REPO, "scripts/holder-dogfood/built/packages", name) : join(HERE, "packages", name));

/** A leg's docs/kit: the named pages, and every page of kit/docs. @param {string} dir  the leg's folder @param {readonly string[]} pages */
export function copyDocs(dir, pages) {
  mkdirSync(join(dir, "docs/kit/docs"), { recursive: true });
  for (const page of pages) {
    mkdirSync(dirname(join(dir, "docs/kit", page)), { recursive: true });
    cpSync(join(REPO, "kit", page), join(dir, "docs/kit", page));
  }
  for (const f of readdirSync(join(REPO, "kit/docs"))) cpSync(join(REPO, "kit/docs", f), join(dir, "docs/kit/docs", f));
}

/** The snapshot a leg's check runs from: the kit and its tools, with no tests or examples. @param {string} kit */
export function copyKit(kit) {
  cpSync(join(REPO, "kit"), join(kit, "kit"), { recursive: true, filter: noTests });
  for (const t of TOOLS) cpSync(join(REPO, "scripts", t), join(kit, "scripts", t), { recursive: true, filter: noTests });
  writeFileSync(join(kit, "package.json"), `{ "type": "module" }\n`);
}

/** @param {string} at  the leg's folder, which must not exist @param {keyof typeof TASKS} name */
export function setupLeg(at, name) {
  const task = TASKS[name];
  mkdirSync(dirname(at), { recursive: true });
  const dir = join(realpathSync(dirname(at)), basename(at));
  const kit = `${dir}.kit`;
  for (const d of [dir, kit]) if (existsSync(d)) throw new Error(`${d} exists; give a fresh directory`);

  copyDocs(dir, PAGES);

  const built = join(kit, "scripts/workbench-language-dogfood/built");
  for (const p of task.given) {
    cpSync(packageDir(p), join(dir, p), { recursive: true });
    cpSync(packageDir(p), join(built, "given", p), { recursive: true });
  }
  copyKit(kit);
  mkdirSync(built, { recursive: true });
  cpSync(join(HERE, "check.js"), join(built, "check.js"));
  // this leg's task alone, as data: tasks.js would name the others
  writeFileSync(join(built, "leg.json"), `${JSON.stringify(task)}\n`);

  cpSync(join(HERE, "tasks", `${name}.md`), join(dir, "task.md"));
  writeFileSync(join(dir, "rules.md"), readFileSync(join(HERE, "rules.md"), "utf8").replaceAll("<DIR>", dir));
  /** @param {string} file @param {string} text */
  const tool = (file, text) => { writeFileSync(join(dir, file), text); chmodSync(join(dir, file), 0o755); };
  tool("check.sh", `#!/bin/sh\n# Builds and plays what is in your folder with the kit's own tools, and prints what they say.\nWBBUILT_TRIAL_LOG='${dir}/log.jsonl' exec node '${built}/check.js' '${dir}'\n`);
  if (task.kind === "authoring") tool("hash.sh", `#!/bin/sh\n# ./hash.sh <package folder> rewrites its wb-package.json "files" with every file's hash.\nexec node '${kit}/scripts/pkg/hash.js' "$@"\n`);
  return { dir, kit };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [dir, name] = process.argv.slice(2);
  if (!dir?.startsWith("/") || !Object.hasOwn(TASKS, name ?? "")) {
    console.error("usage: node setup.js <fresh absolute leg dir> <studio | press | gauge>");
    process.exitCode = 2;
  } else console.log(setupLeg(dir, /** @type {keyof typeof TASKS} */ (name)).dir);
}
