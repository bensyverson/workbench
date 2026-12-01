import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, readFile, writeFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFile } from "node:child_process";
import { promisify } from "node:util";

const run = promisify(execFile);
const build = new URL("../build.js", import.meta.url).pathname;
const check = new URL("../check.js", import.meta.url).pathname;
const survey = new URL("../../../examples/survey/", import.meta.url);

/** @param {import("node:test").TestContext} t */
async function folder(t) {
  const dir = await mkdtemp(join(tmpdir(), "slice-trial-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  return dir;
}

test("the build command makes survey's prompt from the real files and prints its size", async (t) => {
  const out = join(await folder(t), "prompt.md");
  const { stdout } = await run(process.execPath, [build, "<the request>", "--out", out]);
  const prompt = await readFile(out, "utf8");
  const bytes = Number(/(\d+) bytes/.exec(stdout)?.[1]);
  assert.equal(bytes, Buffer.byteLength(prompt));
  assert.ok(bytes < 256 * 1024);
  const text = await readFile(new URL("workbench.js", survey), "utf8");
  assert.ok(prompt.includes(text));
  for (const file of ["site/site.dialect.js", "site/site.grammar.js", "site/site.ui.js", "rover/rover.grammar.js", "tally/tally.dialect.js", "diagnostics/diagnostics.tool.js", "site/site.runtime.js", "rover/rover.runtime.js", "tally/tally.runtime.js"]) assert.ok(prompt.includes(await readFile(new URL(file, survey), "utf8")), file);
  for (const heading of ["# site 0.1.0", "# rover 0.1.0", "# tally 0.1.0", "# diagnostics 0.1.0", "## Outputs", "## Wires"]) assert.ok(prompt.includes(heading), heading);
  assert.match(prompt, /<the request>/);
});

test("the build command prints the prompt itself without --out, and its size apart", async () => {
  const { stdout, stderr } = await run(process.execPath, [build, "<the request>"]);
  assert.match(stdout, /apply\(\{ text \}\)/);
  assert.equal(Number(/(\d+) bytes/.exec(stderr)?.[1]), Buffer.byteLength(stdout));
});

test("the build command takes one request", async () => {
  await assert.rejects(run(process.execPath, [build]), (/** @type {any} */ e) => e.code === 2 && /usage/.test(e.stderr));
});

test("the check command passes survey's own file, kept anywhere under any name", async (t) => {
  const file = join(await folder(t), "returned.js");
  await writeFile(file, await readFile(new URL("workbench.js", survey), "utf8"));
  const { stdout } = await run(process.execPath, [check, file]);
  assert.match(stdout, /checked workbench\.js/);
});

test("the check command fails a file that does not build, at its line", async (t) => {
  const file = join(await folder(t), "returned.js");
  await writeFile(file, (await readFile(new URL("workbench.js", survey), "utf8")).replace("ground.in.probe", "ground.in.prob"));
  await assert.rejects(run(process.execPath, [check, file]), (/** @type {any} */ e) => e.code === 1 && /workbench\.js:\d+: B003/.test(`${e.stdout}${e.stderr}`));
});

test("the check command takes one file that is there", async (t) => {
  await assert.rejects(run(process.execPath, [check]), (/** @type {any} */ e) => e.code === 2 && /usage/.test(e.stderr));
  await assert.rejects(run(process.execPath, [check, join(await folder(t), "gone.js")]), (/** @type {any} */ e) => e.code === 2 && /gone\.js/.test(e.stderr));
});
