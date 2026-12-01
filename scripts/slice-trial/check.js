// `wb check` on a returned workbench file beside survey's packages, in a folder of its own that is removed after.
//
// Usage: node scripts/slice-trial/check.js <file>

import { cp, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import { importedPackages } from "../../kit/core/sources.js";

const survey = fileURLToPath(new URL("../../examples/survey/", import.meta.url));
const wb = fileURLToPath(new URL("../wb/wb.js", import.meta.url));

/** @param {string} why @returns {never} */
function bad(why) {
  console.error(`${why}\nusage: node scripts/slice-trial/check.js <file>`);
  process.exit(2);
}

const args = process.argv.slice(2);
if (args.length !== 1) bad("give one workbench file");
const text = await readFile(args[0], "utf8").catch((e) => bad(`${args[0]} cannot be read: ${e.message}`));
const dir = await mkdtemp(join(tmpdir(), "slice-trial-check-"));
try {
  // survey's own packages, not those the file imports: it may import no other
  for (const name of importedPackages(await readFile(join(survey, "workbench.js"), "utf8"))) await cp(join(survey, name), join(dir, name), { recursive: true });
  await writeFile(join(dir, "workbench.js"), text);
  process.exitCode = spawnSync(process.execPath, [wb, "check", "workbench.js"], { cwd: dir, stdio: "inherit" }).status ?? 1;
} finally {
  await rm(dir, { recursive: true, force: true });
}
