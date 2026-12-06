// check.js as a command: exit codes, the printed lines, and the log. The checker's own tests are leg.test.js.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { main, EXIT } from "../check.js";
import { variant, REF } from "../fixtures/variants.js";

/** Runs `main` with its console output and LENS_BENCH_LOG captured. @param {string[]} argv @param {string} [log] */
async function run(argv, log) {
  /** @type {string[]} */
  const lines = [];
  const was = { log: console.log, error: console.error, env: process.env.LENS_BENCH_LOG, fuzz: process.env.LENS_BENCH_FUZZ };
  console.log = (...a) => { lines.push(a.join(" ")); };
  console.error = (...a) => { lines.push(a.join(" ")); };
  if (log) process.env.LENS_BENCH_LOG = log; else delete process.env.LENS_BENCH_LOG;
  process.env.LENS_BENCH_FUZZ = "0";
  try { return { code: await main(argv), text: lines.join("\n") }; }
  finally { console.log = was.log; console.error = was.error; if (was.env === undefined) delete process.env.LENS_BENCH_LOG; else process.env.LENS_BENCH_LOG = was.env; if (was.fuzz === undefined) delete process.env.LENS_BENCH_FUZZ; else process.env.LENS_BENCH_FUZZ = was.fuzz; }
}

test("the reference leg exits 0, prints its notes, and the log gets one line", async () => {
  const scratch = mkdtempSync(join(tmpdir(), "lens-bench-cli-"));
  try {
    const r = await run([REF], join(scratch, "log.jsonl"));
    assert.equal(r.code, EXIT.ok);
    assert.match(r.text, /no violations/);
    assert.match(r.text, /note: examples\/sonnar\.js: efl 100\.030/);
    const entries = readFileSync(join(scratch, "log.jsonl"), "utf8").trim().split("\n").map((l) => JSON.parse(l));
    assert.equal(entries.length, 1);
    assert.equal(entries[0].ok, true);
    assert.deepEqual(entries[0].codes, []);
    assert.ok(entries[0].measured["examples/sonnar.js"].chart.points >= 8);
  } finally { rmSync(scratch, { recursive: true, force: true }); }
});

test("a leg with a violation exits 1 and prints file, line, code and a fix line", async () => {
  const v = await variant([{ file: "bench/examples/sonnar.js", from: "radius: 57, thickness: 8", to: "radius: 50, thickness: 8" }]);
  try {
    const r = await run([v.dir]);
    assert.equal(r.code, EXIT.violations);
    assert.match(r.text, /sonnar\.js:1: T203 /);
    assert.match(r.text, /\n {2}fix: /);
    assert.match(r.text, /violations?$/);
  } finally { v.done(); }
});

test("a missing folder exits 4, a bad invocation 2, and --help 0", async () => {
  assert.equal((await run(["/nonexistent-lens-bench-leg"])).code, EXIT.target);
  assert.equal((await run([])).code, EXIT.usage);
  assert.equal((await run(["--mode", "view", REF])).code, EXIT.usage);
  const help = await run(["--help"]);
  assert.equal(help.code, EXIT.ok);
  assert.match(help.text, /T2\d\d/);
});
