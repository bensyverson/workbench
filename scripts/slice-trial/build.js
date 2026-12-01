// Builds the prompt for one workbench file and one request from the real files, and says its size.
//
// Usage: node scripts/slice-trial/build.js <workbench file> "<request>" [--out <file>]

import { readFile, writeFile } from "node:fs/promises";
import { byteLength, MAX_PROMPT_BYTES, requestPrompt } from "../../kit/agent/index.js";
import { openCore } from "./session.js";

const USAGE = 'usage: node scripts/slice-trial/build.js <workbench file> "<request>" [--out <file>]';

const args = process.argv.slice(2);
const at = args.indexOf("--out");
const out = at < 0 ? null : args[at + 1];
const rest = at < 0 ? args : [...args.slice(0, at), ...args.slice(at + 2)];
const [workbench, request] = rest;
if (rest.length !== 2 || !request.trim() || rest.some((a) => a.startsWith("--")) || (at >= 0 && !out)) {
  console.error(USAGE);
  process.exit(2);
}
const readme = await readFile(new URL("../../kit/workbench/README.md", import.meta.url), "utf8");
const prompt = requestPrompt(await openCore(workbench), { readme, request });
const size = `prompt: ${byteLength(prompt)} bytes (limit ${MAX_PROMPT_BYTES})`;
if (out) {
  await writeFile(out, prompt);
  console.log(size);
} else {
  process.stdout.write(prompt);
  console.error(size);
}
// a run's timer must not hold the process
process.stdout.write("", () => process.exit(0));
