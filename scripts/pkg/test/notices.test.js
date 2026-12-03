// scripts/pkg/notices.js, driven as a binary on a workbench file, a workbench folder and a package folder.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, realpathSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { tmpdir, homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const NOTICES = fileURLToPath(new URL("../notices.js", import.meta.url));
const CAMERA = fileURLToPath(new URL("../../../examples/gallery/designed-camera", import.meta.url));
const GROTESK = fileURLToPath(new URL("../../../examples/gallery/grotesk/grotesk", import.meta.url));
const scratch = realpathSync(mkdtempSync(join(tmpdir(), "iaw7uQ-notices-")));
after(() => rmSync(scratch, { recursive: true, force: true }));

const run = (/** @type {string[]} */ args) => spawnSync("node", [NOTICES, ...args], { encoding: "utf8" });
/** A folder holding a workbench file. @param {string} name @param {string} text */
const bench = (name, text) => {
  const dir = join(scratch, name);
  mkdirSync(dir);
  writeFileSync(join(dir, "workbench.js"), text);
  return dir;
};

test("notices sees a workbench's packages through links, in the order it imports them, from the folder or the file", () => {
  const r = run([CAMERA]);
  assert.equal(r.status, 0, r.stderr);
  assert.ok(r.stdout.indexOf("lensbench 0.3.0") >= 0);
  assert.ok(r.stdout.indexOf("lensbench 0.3.0") < r.stdout.indexOf("scene 0.1.0"));
  assert.equal(run([join(CAMERA, "workbench.js")]).stdout, r.stdout);
  assert.ok(!r.stdout.includes(homedir()), "no path of this machine");
});

test("notices on a package folder reports that package; --json is the same as data", () => {
  const text = run([GROTESK]);
  assert.equal(text.status, 0, text.stderr);
  assert.match(text.stdout, /grotesk 0\.3\.0/);
  const json = run([GROTESK, "--json"]);
  const data = JSON.parse(json.stdout);
  assert.deepEqual(data.packages.map((/** @type {any} */ p) => [p.label, p.name, p.version, p.origin, p.changes]), [["grotesk", "grotesk", "0.3.0", [], null]]);
  assert.deepEqual(data.diagnostics, []);
});

test("a missing or unreadable package is exit 4 with a remedy, and no partial report", () => {
  const missing = bench("missing", `import { workbench } from "kit/workbench";\nimport { face } from "grotesk";\nimport { no } from "nowhere";\n`);
  mkdirSync(join(missing, "grotesk"));
  writeFileSync(join(missing, "grotesk", "wb-package.json"), "{");
  const r = run([missing]);
  assert.equal(r.status, 4);
  assert.equal(r.stdout, "");
  assert.match(r.stderr, /nowhere/);
  assert.match(r.stderr, /grotesk.*K001/s);
});

test("a workbench file that does not parse, imports a path, or is not there is exit 4, never an empty report", () => {
  const broken = bench("broken", "import {");
  const pathy = bench("pathy", `import { a } from "./a.js";\n`);
  mkdirSync(join(scratch, "bare"));
  for (const target of [broken, pathy, join(scratch, "bare"), join(scratch, "absent")]) {
    const r = run([target]);
    assert.equal(r.status, 4, `${target}: ${r.stdout}`);
    assert.equal(r.stdout, "");
    assert.match(r.stderr, /error: /);
  }
});

test("a workbench that imports no package says so", () => {
  const r = run([bench("kitonly", `import { workbench } from "kit/workbench";\n`)]);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /no packages/);
});

test("a package a workbench file only re-exports from is in the report, or the report is refused", () => {
  for (const [name, line] of [["reexport", `export { a } from "nowhere";`], ["reexportall", `export * from "nowhere";`]]) {
    const r = run([bench(name, `import { workbench } from "kit/workbench";\n${line}\n`)]);
    assert.equal(r.status, 4, `${line}: ${r.stdout}`);
    assert.match(r.stderr, /nowhere/);
  }
});

test("bare and --help are the primer, exit 0; a malformed invocation is exit 2", () => {
  for (const args of [[], ["--help"], ["-h"]]) {
    const r = run(args);
    assert.equal(r.status, 0);
    assert.match(r.stdout, /notices\.js <workbench file or folder>/);
  }
  for (const args of [["a", "b"], ["--wat"], ["--json"]]) assert.equal(run(args).status, 2, args.join(" "));
});
