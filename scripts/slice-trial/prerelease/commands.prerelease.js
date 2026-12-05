import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, readFile, writeFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { execFile } from "node:child_process";
import { promisify } from "node:util";

const run = promisify(execFile);
const build = fileURLToPath(new URL("../build.js", import.meta.url));
const evaluate = fileURLToPath(new URL("../eval.js", import.meta.url));
const survey = new URL("../../../examples/survey/", import.meta.url);
const workbench = fileURLToPath(new URL("workbench.js", survey));
const views = fileURLToPath(new URL("../../../examples/views/workbench.js", import.meta.url));

/** @param {import("node:test").TestContext} t */
async function folder(t) {
  const dir = await mkdtemp(join(tmpdir(), "slice-trial-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  return dir;
}

test("the build command makes a workbench's prompt from the real files and prints its size", async (t) => {
  const out = join(await folder(t), "prompt.md");
  const { stdout } = await run(process.execPath, [build, workbench, "<the request>", "--out", out]);
  const prompt = await readFile(out, "utf8");
  const bytes = Number(/(\d+) bytes/.exec(stdout)?.[1]);
  assert.equal(bytes, Buffer.byteLength(prompt));
  assert.ok(bytes < 256 * 1024);
  assert.ok(prompt.includes(await readFile(workbench, "utf8")));
  for (const file of ["site/site.dialect.js", "site/site.grammar.js", "site/site.ui.js", "rover/rover.grammar.js", "tally/tally.dialect.js", "diagnostics/diagnostics.tool.js", "site/site.runtime.js", "rover/rover.runtime.js", "tally/tally.runtime.js"]) assert.ok(prompt.includes(await readFile(new URL(file, survey), "utf8")), file);
  for (const heading of ["# site 0.1.0", "# rover 0.1.0", "# tally 0.1.0", "# diagnostics 0.1.0", "## Outputs", "## Wires"]) assert.ok(prompt.includes(heading), heading);
  assert.match(prompt, /<the request>/);
});

test("the build command takes any workbench, and prints the prompt itself without --out, its size apart", async () => {
  const { stdout, stderr } = await run(process.execPath, [build, views, "<the request>"]);
  assert.ok(stdout.includes(await readFile(views, "utf8")));
  assert.match(stdout, /`eval`/);
  assert.equal(Number(/(\d+) bytes/.exec(stderr)?.[1]), Buffer.byteLength(stdout));
});

test("the build command takes a workbench file and one request", async () => {
  for (const args of [[], [workbench], [workbench, " "], [workbench, "a", "b"]]) {
    await assert.rejects(run(process.execPath, [build, ...args]), (/** @type {any} */ e) => e.code === 2 && /usage/.test(e.stderr), JSON.stringify(args));
  }
});

test("the eval command prints what the tool returns, and the session keeps the text between calls", async (t) => {
  const dir = await folder(t);
  const session = join(dir, "session");
  const call = async (/** @type {string} */ code) => {
    const file = join(dir, "code.js");
    await writeFile(file, code);
    return (await run(process.execPath, [evaluate, workbench, session, file])).stdout;
  };
  const text = await readFile(workbench, "utf8");
  assert.equal(await call("return wb.source().length;"), `${text.length}\n`);
  const applied = await call(`return (await wb.edit('"reach", { value: 6', '"reach", { value: 7')).ok;`);
  assert.equal(applied, "true\n");
  assert.equal(await call("return /\"reach\", \\{ value: 7/.test(wb.source());"), "true\n");
  assert.equal(await readFile(join(session, "workbench.js"), "utf8"), text.replace('"reach", { value: 6', '"reach", { value: 7'));
  assert.equal(await readFile(workbench, "utf8"), text, "the example is not written");
  assert.match(await call("\nthrow new Error('no');"), /^Error: no\n {2}at line 2 of your code\n$/);
  const steps = (await readFile(join(session, "steps.jsonl"), "utf8")).trim().split("\n").map((l) => JSON.parse(l));
  assert.deepEqual(steps.map((s) => [s.changed, s.error]), [[false, false], [true, false], [false, false], [false, true]]);
  assert.equal(steps[1].result, "true");
});

test("the eval command takes a workbench, a session folder and a code file that are there", async (t) => {
  const dir = await folder(t);
  for (const args of [[], [workbench, dir], [join(dir, "gone.js"), dir, workbench], [workbench, dir, join(dir, "gone.js")]]) {
    await assert.rejects(run(process.execPath, [evaluate, ...args]), (/** @type {any} */ e) => e.code === 2 && /usage/.test(e.stderr), JSON.stringify(args));
  }
});
