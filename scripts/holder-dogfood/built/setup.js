// Sets up one leg of the built holder dogfood: node setup.js <leg dir> <orbits | sheet | bench>
// Writes the leg's folder (<leg dir>) and, beside it, a snapshot of the kit and the checker (<leg dir>.kit) with no
// tests, examples, project documents, tasks or other packages in it, which is what check.sh runs.

import { chmodSync, cpSync, existsSync, mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { TASKS } from "./tasks.js";

const HERE = fileURLToPath(new URL(".", import.meta.url));
const REPO = resolve(HERE, "../../..");

/** The pages a leg reads, laid out as in the repository so links between them hold. */
export const PAGES = ["START.md", "API.md", "glossary.md", "define/README.md", "compose/README.md", "package/README.md", "run/README.md", "seam/README.md", "view/README.md"];

const LEFT_OUT = new Set(["test", "prerelease", "fixtures", "dialects", "examples", "runs"]);
const noTests = (/** @type {string} */ src) => !LEFT_OUT.has(basename(src));

/** @param {string} dir @param {keyof typeof TASKS} name */
export function setupLeg(dir, name) {
  const task = TASKS[name];
  const kit = `${dir}.kit`;
  for (const d of [dir, kit]) if (existsSync(d)) throw new Error(`${d} exists; give a fresh directory`);
  mkdirSync(join(dir, "docs/kit/docs"), { recursive: true });
  for (const page of PAGES) cpSync(join(REPO, "kit", page), join(dir, "docs/kit", page));
  for (const f of readdirSync(join(REPO, "kit/docs"))) cpSync(join(REPO, "kit/docs", f), join(dir, "docs/kit/docs", f));
  for (const g of task.given) {
    cpSync(join(HERE, "packages", g), join(dir, g), { recursive: true });
    cpSync(join(HERE, "packages", g), join(kit, "scripts/holder-dogfood/built/given", g), { recursive: true });
  }

  cpSync(join(REPO, "kit"), join(kit, "kit"), { recursive: true, filter: noTests });
  for (const s of ["wb", "pkg", "pkg-trial/checker", "ui-trial/checker", "define-trial/checker"]) cpSync(join(REPO, "scripts", s), join(kit, "scripts", s), { recursive: true, filter: noTests });
  writeFileSync(join(kit, "package.json"), `{ "type": "module" }\n`);
  const built = join(kit, "scripts/holder-dogfood/built");
  for (const f of ["check.js", "tasks.js"]) cpSync(join(HERE, f), join(built, f));
  writeFileSync(join(built, "task-name"), `${name}\n`);

  cpSync(join(HERE, "tasks", `${name}.md`), join(dir, "task.md"));
  cpSync(join(HERE, "rules.md"), join(dir, "rules.md"));
  writeFileSync(join(dir, "check.sh"), `#!/bin/sh\n# ./check.sh checks everything; ./check.sh <file>.js plays one composing file.\nHOLDER_TRIAL_LOG=${dir}/log.jsonl exec node ${built}/check.js ${dir} "$@"\n`);
  writeFileSync(join(dir, "hash.sh"), `#!/bin/sh\n# ./hash.sh <package folder> rewrites its wb-package.json "files" with every file's hash.\nexec node ${kit}/scripts/pkg/hash.js "$@"\n`);
  for (const f of ["check.sh", "hash.sh"]) chmodSync(join(dir, f), 0o755);
  return { dir, kit };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [dir, name] = process.argv.slice(2);
  if (!dir?.startsWith("/") || !Object.hasOwn(TASKS, name ?? "")) {
    console.error("usage: node setup.js <fresh absolute leg dir> <orbits | sheet | bench>");
    process.exitCode = 2;
  } else console.log(setupLeg(dir, /** @type {keyof typeof TASKS} */ (name)).dir);
}
