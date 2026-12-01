// Runs one eval call as the page's tool would, and prints exactly what it returns. The session folder keeps the text
// in force between calls (workbench.js) and a line for each call (steps.jsonl); the workbench file given is not written.
//
// Usage: node scripts/slice-trial/eval.js <workbench file> <session folder> <code file>

import { appendFile, mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { createEvalTool } from "../../kit/agent/index.js";
import { ENV, openCore } from "./session.js";

/** @param {string} why @returns {never} */
function bad(why) {
  console.error(`${why}\nusage: node scripts/slice-trial/eval.js <workbench file> <session folder> <code file>`);
  process.exit(2);
}
/** @param {string} path */
const read = (path) => readFile(path, "utf8").catch((e) => bad(`${path} cannot be read: ${e.message}`));

const args = process.argv.slice(2);
if (args.length !== 3) bad("give a workbench file, a session folder and a code file");
const [workbench, folder, codeFile] = args;
const code = await read(codeFile);
await read(workbench);
const kept = join(folder, "workbench.js");
const text = await readFile(kept, "utf8").catch((e) => (e.code === "ENOENT" ? undefined : bad(`${kept} cannot be read: ${e.message}`)));
const core = await openCore(workbench, text);
await mkdir(folder, { recursive: true });
const { tool } = createEvalTool({
  core, env: ENV,
  onStep: (step) => { void appendFile(join(folder, "steps.jsonl"), `${JSON.stringify(step)}\n`); },
});
const result = await tool.execute({ code });
await writeFile(kept, /** @type {string} */ (core.text));
// a timer the code or a run left behind must not hold the process
process.stdout.write(`${result}\n`, () => process.exit(0));
