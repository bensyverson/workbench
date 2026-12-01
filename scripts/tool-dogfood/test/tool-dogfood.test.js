// What a bench leg is given, and its check run as the leg runs it: the reference solution passes and prints each
// preview, and a broken one is refused with the kit's own diagnostic. The reference is the harness's alone.

import { describe, test } from "node:test";
import assert from "node:assert/strict";
import { execFile, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { setupLeg, GIVEN, SECTIONS } from "../setup.js";
import { observe } from "../observe.js";
import { record } from "../record.js";

const HERE = fileURLToPath(new URL("..", import.meta.url));

/** @param {string} dir @returns {string[]} every file under dir */
const walk = (dir) => readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)]));

/** Sets a leg up in a fresh temporary folder, removed when the test ends. */
function leg(/** @type {import("node:test").TestContext} */ t) {
  const parent = mkdtempSync(join(tmpdir(), "tooldf-"));
  t.after(() => rmSync(parent, { recursive: true, force: true }));
  const { dir, kit } = setupLeg(join(parent, "leg"));
  const read = (/** @type {string} */ f) => readFileSync(join(dir, f), "utf8");
  /** @returns {Promise<{ status: number, out: string }>} */
  const check = () => new Promise((done) => {
    execFile(join(dir, "check.sh"), { encoding: "utf8" }, (error, stdout, stderr) => done({ status: error ? Number(error.code) : 0, out: `${stdout}${stderr}` }));
  });
  const hash = () => assert.equal(spawnSync(join(dir, "hash.sh"), ["worst"], { cwd: dir }).status, 0);
  /** The reference solution and an empty report under each heading. */
  const solve = () => {
    cpSync(join(HERE, "reference"), dir, { recursive: true });
    writeFileSync(join(dir, "REPORT.md"), SECTIONS.map((s) => `## ${s}\n`).join("\n"));
  };
  const edit = (/** @type {string} */ f, /** @type {string} */ was, /** @type {string} */ is) => {
    const text = read(f);
    assert.ok(text.includes(was), `${f} holds ${was}`);
    writeFileSync(join(dir, f), text.replace(was, is));
  };
  const log = () => read("log.jsonl").trim().split("\n").map((l) => JSON.parse(l));
  return { dir, kit, read, check, hash, solve, edit, log };
}

describe("the tool dogfood's bench leg", { concurrency: true }, () => {
  test("a leg gets the task, rules, pages, studio and tools, and nothing of the survey or a solution", (t) => {
    const l = leg(t);
    assert.deepEqual(readdirSync(l.dir).sort(), ["check.sh", "docs", "drums", "hash.sh", "loops", "rules.md", "task.md", "tone", "transport", "workbench.js"]);
    for (const f of ["START.md", "API.md", "panel/README.md", "package/README.md", "workbench/README.md", "define/README.md", "docs/record.md"]) assert.ok(existsSync(join(l.dir, "docs/kit", f)), f);
    assert.ok(l.read("rules.md").includes(`${l.kit}/scripts/wb/wb.js`));
    for (const file of [...walk(l.dir), ...walk(l.kit)]) {
      assert.doesNotMatch(file, /\/examples\/|survey|tool-dogfood\/(reference|task|README)/, file);
      assert.doesNotMatch(readFileSync(file, "utf8"), /defineTool\("(diagnostics|worst)"|import \{ (diagnostics|worst) \}/, file);
    }
    // whether the pages teach the import, the manifest and the previews is the question of the run
    for (const f of ["task.md", "rules.md"]) assert.doesNotMatch(l.read(f), /import \{|defineTool|"entry"|preview|reveal/, f);
  });

  test("the studio as given builds with warnings at a line of its file, and is told it has no tool", async (t) => {
    const l = leg(t);
    const wb = spawnSync(process.execPath, [join(l.kit, "scripts/wb/wb.js"), "check", "workbench.js", "--json"], { cwd: l.dir, encoding: "utf8" });
    const { diagnostics } = JSON.parse(wb.stdout.trim().split("\n").pop() ?? "").result;
    assert.deepEqual(diagnostics.map((/** @type {any} */ d) => [d.code, d.severity]), [["S126", "warning"], ["S126", "warning"], ["S120", "warning"]]);
    assert.ok(diagnostics.every((/** @type {any} */ d) => d.file?.endsWith("workbench.js") && d.line > 0), JSON.stringify(diagnostics));
    const none = await l.check();
    assert.equal(none.status, 1, none.out);
    assert.match(none.out, /^G002 \(check\.sh\): no folder of your own holds a wb-package\.json$/m);
    assert.match(none.out, /^G004 \(check\.sh\): there is no REPORT\.md$/m);
  });

  test("the reference passes, prints each preview, and the run is logged with the leg's files alone", async (t) => {
    const l = leg(t);
    l.solve();
    const good = await l.check();
    assert.equal(good.status, 0, good.out);
    assert.match(good.out, /^package {3}worst {3}a tool: 1 view, its previews checked$/m);
    for (const state of ["none", "warning", "mixed"]) assert.match(good.out, new RegExp(`^first · state ${state} · `, "m"));
    assert.match(good.out, /Show the line/);
    const [entry] = l.log();
    assert.equal(entry.failed, false);
    assert.ok(entry.codes.includes("S120"), JSON.stringify(entry.codes));
    assert.ok(entry.files["worst/first.js"] && entry.files["workbench.js"] && entry.files["REPORT.md"]);
    assert.ok(!Object.keys(entry.files).some((f) => f.startsWith("loops/") || f.startsWith("docs/")));
  });

  test("a default import fails with the kit's own words; a changed given package is G001", async (t) => {
    const l = leg(t);
    l.solve();
    l.edit("workbench.js", "import { worst }", "import worst");
    const bad = await l.check();
    assert.equal(bad.status, 1, bad.out);
    assert.doesNotMatch(bad.out, /^G00/m);
    l.edit("tone/README.md", "synth", "synthesizer");
    assert.match((await l.check()).out, /^G001 \(check\.sh\): tone\/ is a given package and was changed \(README\.md\)/m);
  });

  test("a view with no previews fails; a package the studio does not import is G003", async (t) => {
    const l = leg(t);
    l.solve();
    l.edit("worst/first.js", "export const previews", "const previews");
    l.hash();
    const bare = await l.check();
    assert.equal(bare.status, 1, bare.out);
    assert.match(bare.out, /\bW011\b/);

    l.edit("workbench.js", `import { worst } from "worst";\n`, "");
    l.edit("workbench.js", "{ share: 1, cell: worst.view.first },", "");
    assert.match((await l.check()).out, /^G003 \(check\.sh\): workbench\.js does not import your package worst$/m);
  });

  test("what is counted: the import's form, the facts and acts, the previews, the placing", () => {
    const given = Object.fromEntries(["wb-package.json", "worst.tool.js", "first.js"].map((f) => [`worst/${f}`, readFileSync(join(HERE, "reference/worst", f), "utf8")]));
    const files = { ...given, "workbench.js": readFileSync(join(HERE, "reference/workbench.js"), "utf8") };
    assert.deepEqual(observe(files), {
      givenLinesKept: true,
      packages: [{
        folder: "worst", entry: ["tool"], imported: "named", placed: true, handedToPart: false,
        reads: ["diagnostics"], acts: ["reveal"],
        views: [{ view: "first", panel: "./first.js", previews: ["none", "warning", "mixed"] }],
      }],
    });
    const other = observe({ ...given, "workbench.js": `import w from "worst";\nexport default () => w.part(w);\n` });
    assert.equal(other.givenLinesKept, false);
    assert.equal(other.packages[0].imported, "default");
    assert.equal(other.packages[0].placed, false);
    assert.equal(other.packages[0].handedToPart, true);
    assert.deepEqual(observe({ "workbench.js": "(" }), { givenLinesKept: false, packages: [] });
  });

  test("a finished leg is recorded: the hand-in, the check, what was counted at the first run and the last", async (t) => {
    const l = leg(t);
    l.solve();
    l.edit("workbench.js", "import { worst }", "import worst");
    await l.check();
    l.edit("workbench.js", "import worst", "import { worst }");
    await l.check();
    const runs = mkdtempSync(join(tmpdir(), "tooldf-runs-"));
    t.after(() => rmSync(runs, { recursive: true, force: true }));
    const to = record(l.dir, "haiku", runs);
    assert.match(to, /\d{4}-\d\d-\d\d-bench-haiku$/);
    assert.deepEqual(readdirSync(to).sort(), ["REPORT.md", "brief.txt", "check.txt", "log.jsonl", "observed.json", "workbench.js", "worst"]);
    const seen = JSON.parse(readFileSync(join(to, "observed.json"), "utf8"));
    assert.equal(seen.checks, 2);
    assert.equal(seen.first.failed, true);
    assert.equal(seen.first.observed.packages[0].imported, "default");
    assert.equal(seen.last.packages[0].imported, "named");
    assert.match(readFileSync(join(to, "check.txt"), "utf8"), /check\.sh: passed/);
    assert.equal(readFileSync(join(to, "log.jsonl"), "utf8").trim().split("\n").length, 2);
  });

  test("the given packages are the studio's", () => assert.deepEqual([...GIVEN].sort(), ["drums", "loops", "tone", "transport"]));
});
