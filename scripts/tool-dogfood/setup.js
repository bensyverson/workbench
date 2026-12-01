// Sets up one leg of the tool dogfood: node setup.js <leg dir>
// Writes the leg's folder (the task, the rules, the kit's pages, the studio and its packages) and, beside it, a
// snapshot of the kit, its tools and the check (<leg dir>.kit). No example, test, project document or reference
// solution is in either: a leg that saw a tool would copy it.

import { chmodSync, cpSync, existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { PAGES, packageDir, copyDocs, copyKit } from "../workbench-language-dogfood/built/setup.js";

const HERE = fileURLToPath(new URL(".", import.meta.url));

/** The studio's packages, as the workbench language dogfood has them. */
export const GIVEN = ["loops", "tone", "drums", "transport"];

/** The headings of REPORT.md, as task.md lists them. */
export const SECTIONS = ["Difficulty", "What I wrote and why", "Where the pages made me guess", "How I know it works", "What I wanted to write and could not"];

/** @param {string} at  the leg's folder, which must not exist */
export function setupLeg(at) {
  mkdirSync(dirname(at), { recursive: true });
  const dir = join(realpathSync(dirname(at)), basename(at));
  const kit = `${dir}.kit`;
  for (const d of [dir, kit]) if (existsSync(d)) throw new Error(`${d} exists; give a fresh directory`);

  // a tool's views are panels, and API.md sends a reader to the panel's page
  copyDocs(dir, [...PAGES, "panel/README.md"]);
  copyKit(kit);

  const packet = join(kit, "scripts/tool-dogfood");
  for (const p of GIVEN) {
    cpSync(packageDir(p), join(dir, p), { recursive: true });
    cpSync(packageDir(p), join(packet, "given", p), { recursive: true });
  }
  cpSync(join(HERE, "given/workbench.js"), join(dir, "workbench.js"));
  cpSync(join(HERE, "check.js"), join(packet, "check.js"));
  cpSync(join(HERE, "../workbench-language-dogfood/built/check.js"), join(kit, "scripts/workbench-language-dogfood/built/check.js"));
  writeFileSync(join(packet, "leg.json"), `${JSON.stringify({ given: GIVEN, sections: SECTIONS })}\n`);

  cpSync(join(HERE, "task.md"), join(dir, "task.md"));
  writeFileSync(join(dir, "rules.md"), readFileSync(join(HERE, "rules.md"), "utf8").replaceAll("<DIR>", dir));
  /** @param {string} file @param {string} text */
  const script = (file, text) => { writeFileSync(join(dir, file), text); chmodSync(join(dir, file), 0o755); };
  script("check.sh", `#!/bin/sh\n# Loads your studio and your package with the kit's own tools, and prints what they say.\nTOOL_TRIAL_LOG='${dir}/log.jsonl' exec node '${packet}/check.js' '${dir}'\n`);
  script("hash.sh", `#!/bin/sh\n# ./hash.sh <package folder> rewrites its wb-package.json "files" with every file's hash.\nexec node '${kit}/scripts/pkg/hash.js' "$@"\n`);
  return { dir, kit };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [dir] = process.argv.slice(2);
  if (!dir?.startsWith("/")) {
    console.error("usage: node setup.js <fresh absolute leg dir>");
    process.exitCode = 2;
  } else console.log(setupLeg(dir).dir);
}
