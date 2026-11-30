// A package that never gives the thread back: wb still ends. Slow, since it waits out the guard and its grace.

import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { duoDir } from "../test/fixture.js";

const WB = fileURLToPath(new URL("../wb.js", import.meta.url));

/** @param {string} dir @param {string[]} args */
const wb = (dir, args) => spawnSync(process.execPath, [WB, "run", "duo.js", ...args], { cwd: dir, encoding: "utf8", timeout: 30_000 });

test("a step that never returns is ended by the wall guard: exit 3, with no report", async () => {
  const dir = await duoDir({ keys: [["keys.runtime.js", "step: (s, { events }) => {", "step: (s, { events }) => {\n    for (;;);"]] });
  const r = wb(dir, ["--wall-guard", "0.5", "--json"]);
  assert.equal(r.status, 3, r.stderr);
  const out = JSON.parse(r.stdout);
  assert.equal(out.error.code, "wall_guard");
  assert.equal(out.result, undefined);
  assert.match(r.stderr, /^wb: wall_guard: .*did not return.*\nremedy: .*\n$/);
  rmSync(dir, { recursive: true });
});

test("a module whose await never settles is the wall guard's too, with no source of wb's printed", async () => {
  const dir = await duoDir({ keys: [["keys.runtime.js", "// Four beats", "await new Promise(() => {});\n// Four beats"]] });
  const r = wb(dir, ["--wall-guard", "0.5"]);
  assert.equal(r.status, 3, r.stderr);
  assert.match(r.stderr, /^wb: wall_guard: .*did not return/);
  rmSync(dir, { recursive: true });
});

test("a package that ends the thread is wb's failure, exit 5, not a clean run", async () => {
  const dir = await duoDir({ keys: [["keys.runtime.js", "step: (s, { events }) => {", "step: (s, { events }) => {\n    process.exit(0);"]] });
  const r = wb(dir, []);
  assert.equal(r.status, 5, r.stdout + r.stderr);
  assert.match(r.stderr, /^wb: internal: the play ended without a report/);
  rmSync(dir, { recursive: true });
});
