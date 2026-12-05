// What a built leg is given, and its check run as the leg runs it: the reference solutions pass, and a broken one
// is refused with the kit's own diagnostic. The references are the harness's: no leg is given them.

import { describe, test } from "node:test";
import assert from "node:assert/strict";
import { execFile, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { checkPackageDir } from "../../../pkg-trial/checker/index.js";
import { setupLeg, packageDir } from "../setup.js";
import { observe } from "../observe.js";
import { TASKS } from "../tasks.js";

const BUILT = fileURLToPath(new URL("..", import.meta.url));

/** Sets a leg up in a fresh temporary folder, removed when the test ends. */
function leg(/** @type {import("node:test").TestContext} */ t, /** @type {keyof typeof TASKS} */ task) {
  const parent = mkdtempSync(join(tmpdir(), "wbbuilt-"));
  t.after(() => rmSync(parent, { recursive: true, force: true }));
  const { dir, kit } = setupLeg(join(parent, "leg"), task);
  const read = (/** @type {string} */ f) => readFileSync(join(dir, f), "utf8");
  /** @returns {Promise<{ status: number, out: string }>} */
  const check = () => new Promise((done) => {
    execFile(join(dir, "check.sh"), { encoding: "utf8" }, (error, stdout, stderr) => done({ status: error ? Number(error.code) : 0, out: `${stdout}${stderr}` }));
  });
  /** The reference solution and an empty report under each heading. */
  const solve = () => {
    cpSync(join(BUILT, "reference", task), dir, { recursive: true });
    writeFileSync(join(dir, "REPORT.md"), TASKS[task].sections.map((s) => `## ${s}\n`).join("\n"));
  };
  const edit = (/** @type {string} */ f, /** @type {string} */ was, /** @type {string} */ is) => {
    const text = read(f);
    assert.ok(text.includes(was), `${f} holds ${was}`);
    writeFileSync(join(dir, f), text.replace(was, is));
  };
  const log = () => read("log.jsonl").trim().split("\n").map((l) => JSON.parse(l));
  return { dir, kit, read, check, solve, edit, log };
}

describe("the built legs", { concurrency: true }, () => {
  test("every package of the harness loads as it is hashed", async () => {
    for (const name of new Set([...TASKS.studio.given, ...TASKS.press.given])) {
      const r = await checkPackageDir(packageDir(name));
      assert.deepEqual(r.diagnostics, [], name);
    }
  });

  test("a leg gets its task, the rules, the kit's pages, its packages and the check, and no solution or other task", (t) => {
    const studio = leg(t, "studio");
    assert.ok(studio.read("rules.md").includes(`${studio.kit}/scripts/wb/wb.js`), "the rules name this leg's own wb");
    assert.deepEqual(readdirSync(studio.dir).sort(), ["check.sh", "docs", "drums", "loops", "rules.md", "task.md", "tone", "transport"]);
    for (const f of ["START.md", "API.md", "glossary.md", "docs/record.md", "define/README.md", "workbench/README.md", "workbench/record.md", "package/README.md", "run/README.md", "seam/README.md", "view/README.md"]) {
      assert.ok(existsSync(join(studio.dir, "docs/kit", f)), f);
    }
    for (const gone of ["reference", "tasks", "tasks.js", "packages", "README.md"]) assert.ok(!existsSync(join(studio.kit, "scripts/workbench-language-dogfood/built", gone)), gone);
    for (const gone of ["project", "examples", "kit/test", "kit/workbench/test", "scripts/holder-dogfood"]) assert.ok(!existsSync(join(studio.kit, gone)), gone);
    // whether a leg finds this edge word by itself is a question of the run
    for (const f of ["task.md", "rules.md", "loops/README.md", "transport/README.md"]) assert.doesNotMatch(studio.read(f), /stretch/i, f);

    const gauge = leg(t, "gauge");
    assert.deepEqual(readdirSync(gauge.dir).sort(), ["check.sh", "docs", "hash.sh", "rules.md", "task.md"]);
    assert.doesNotMatch(readFileSync(join(gauge.kit, "scripts/workbench-language-dogfood/built/leg.json"), "utf8"), /workbench\.js|loops|chart/);
  });

  test("studio: the reference passes; a missing port is the kit's B003, and the run is logged with its files", async (t) => {
    const l = leg(t, "studio");
    l.solve();
    const good = await l.check();
    assert.equal(good.status, 0, good.out);
    // the reference writes a page wire, which since auto-wiring is the kit's warning S130
    assert.match(good.out, /^checked workbench\.js: 0 errors, 1 warning; no input was sent$/m);
    assert.match(good.out, /^running {3}orbits$/m);

    l.edit("workbench.js", "head.in.tempo", "head.in.temp");
    const bad = await l.check();
    assert.equal(bad.status, 1, bad.out);
    assert.match(bad.out, /^workbench\.js:\d+: B003 workbench 'studio', \.wire: argument 2: head has no input 'temp'\. Did you mean 'tempo'\?$/m);
    const entries = l.log();
    assert.equal(entries.length, 2);
    assert.ok(entries[1].codes.includes("B003"), JSON.stringify(entries[1].codes));
    assert.match(entries[1].files["workbench.js"], /head\.in\.temp\b/);
    assert.ok(!Object.keys(entries[1].files).some((f) => f.startsWith("loops/")));
  });

  test("press: the reference passes; an unfed input is the kit's S113, and a changed package is G001", async (t) => {
    const l = leg(t, "press");
    l.solve();
    const good = await l.check();
    assert.equal(good.status, 0, good.out);

    l.edit("workbench.js", ".wire(heading.out.measures, book.in.metrics.heading)", "");
    const bad = await l.check();
    assert.equal(bad.status, 1, bad.out);
    assert.match(bad.out, /^workbench\.js:\d+: S113 /m);

    l.edit("face/README.md", "A typeface", "A type face");
    assert.match((await l.check()).out, /^G001 \(check\.sh\): face\/ is a given package and was changed \(README\.md\)/m);
  });

  test("gauge: the reference passes; a port with no max is the kit's D033, and an unlisted example is G003", async (t) => {
    const l = leg(t, "gauge");
    l.solve();
    const good = await l.check();
    assert.equal(good.status, 0, good.out);
    assert.match(good.out, /^gauge: no violations$/m);
    assert.match(good.out, /^played {4}gauge\/example\.js: /m);

    l.edit("gauge/gauge.runtime.js", ", out: { passed: 8 }", "");
    l.edit("gauge/wb-package.json", `"examples": [\n    "example.js"\n  ]`, `"examples": []`);
    assert.equal(spawnSync(join(l.dir, "hash.sh"), ["gauge"], { cwd: l.dir }).status, 0);
    const bad = await l.check();
    assert.equal(bad.status, 1, bad.out);
    assert.match(bad.out, /\bD033\b/);
    assert.match(bad.out, /^G003 \(check\.sh\): gauge\/wb-package\.json does not list example\.js/m);
  });

  test("an empty folder is told what is missing", async (t) => {
    const l = leg(t, "gauge");
    const none = await l.check();
    assert.equal(none.status, 1, none.out);
    assert.match(none.out, /^G002 \(check\.sh\): gauge\/gauge\.dialect\.js is not in your folder$/m);
    assert.match(none.out, /^G004 \(check\.sh\): there is no REPORT\.md$/m);
  });
});

test("what the integrator counts: the edge words, hits, the clock", () => {
  const studio = observe("studio", { "workbench.js": readFileSync(join(BUILT, "reference/studio/workbench.js"), "utf8") });
  assert.deepEqual(studio.edges, ["stretch"]);
  assert.equal(studio.leave, 1);
  assert.equal(studio.wireEach, 1);
  const press = observe("press", { "workbench.js": readFileSync(join(BUILT, "reference/press/workbench.js"), "utf8") });
  assert.deepEqual(press.edges, ["object"]);
  assert.deepEqual(press.hits, ["none"]);
  assert.equal(press.clock, "none");
  assert.ok(observe("gauge", { "gauge/gauge.dialect.js": "export const x = { frames: {}, extent: 1 };" }).keys?.includes("extent"));
});
