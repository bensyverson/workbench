// `wb preview` through the binary, on a survey's tally with a panel (no game): each preview state's boxes and problems,
// the pictures, a panel with no previews, and every refusal with its remedy.

import { describe, test, after } from "node:test";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { surveyWithPanel } from "../test/panel-fixture.js";

const WB = fileURLToPath(new URL("../wb.js", import.meta.url));

/** @param {string[]} args @param {string} cwd @returns {Promise<{ status: number, stdout: string, stderr: string }>} */
const wb = (args, cwd) => new Promise((resolve) => {
  execFile(process.execPath, [WB, ...args], { cwd, timeout: 30_000 }, (error, stdout, stderr) => resolve({ status: error ? Number(/** @type {any} */ (error).code) : 0, stdout, stderr }));
});

/** @type {string[]} */
const made = [];
after(() => { for (const dir of made) rmSync(dir, { recursive: true, force: true }); });

/** The survey with `text` as its tally's panel, written to a new folder. @param {string} text */
async function written(text) {
  const dir = mkdtempSync(join(tmpdir(), "wb-preview-"));
  made.push(dir);
  const source = /** @type {any} */ (await surveyWithPanel(text));
  writeFileSync(join(dir, source.glue.path), source.glue.text);
  for (const [name, files] of Object.entries(source.packages)) {
    for (const [path, content] of Object.entries(/** @type {Record<string, string | Uint8Array>} */ (files))) {
      mkdirSync(dirname(join(dir, name, path)), { recursive: true });
      writeFileSync(join(dir, name, path), content);
    }
  }
  return dir;
}

const LAYOUT = `export function layout({ state }, ui) {
  return ui.col({ pad: 8, gap: 4 }, ui.text(state.title, { bold: true }), ui.text("found " + state.found));
}
`;
const PREVIEWS = `export const previews = {
  none: { size: [200, 60], snapshot: { state: { title: "Survey", found: 0 } } },
  long: { size: [100, 60], snapshot: { state: { title: "A survey with a very long title", found: 12 } } },
};
`;
const TABBED = `export function layout(s, ui) { return ui.tabs({ labels: ["one", "two"] }, ui.text("a"), ui.text("b")); }\n`;
const isPng = (/** @type {string} */ path) => readFileSync(path).subarray(1, 4).toString() === "PNG";

describe("wb preview", { concurrency: true }, () => {
  test("prints each preview state's boxes and problems, and exits 1 when one has a problem", async () => {
    const dir = await written(LAYOUT + PREVIEWS);
    const r = await wb(["preview", "workbench.js", "log.view.list"], dir);
    assert.equal(r.status, 1, r.stdout + r.stderr);
    assert.match(r.stdout, /^log\.view\.list · state none · 200x60\ncol 0,0 200x\d+ pad=8 gap=4\n  text 8,8 [\dx]+ "Survey" bold\n  text [^\n]*"found 0"\nproblems: none\n/);
    assert.match(r.stdout, /\n\nlog\.view\.list · state long · 100x60\n[\s\S]*problems:\n  1 clipped  col\/text\[0\][^\n]*\n    fix: /);
    assert.equal(r.stderr, "");
  });

  test("--state takes one state, --size another cell, and a clean one exits 0", async () => {
    const dir = await written(LAYOUT + PREVIEWS);
    const one = await wb(["preview", "workbench.js", "log.view.list", "--state", "none"], dir);
    assert.equal(one.status, 0, one.stdout + one.stderr);
    assert.doesNotMatch(one.stdout, /state long/);
    const wide = await wb(["preview", "workbench.js", "list", "--state=long", "--size=300x80"], dir);
    assert.equal(wide.status, 0, wide.stdout + wide.stderr);
    assert.match(wide.stdout, /^log\.view\.list · state long · 300x80\ncol 0,0 300x/);
  });

  test("a package folder previews its panel's states by the view's name, and needs no run", async () => {
    const dir = await written(LAYOUT + PREVIEWS);
    const r = await wb(["preview", "tally", "list", "--state", "none"], dir);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.stdout, /^list · state none · 200x60\n/);
  });

  test("a panel with no previews is previewed from the run's first snapshot, at 360x240 or --size", async () => {
    const dir = await written(LAYOUT);
    const r = await wb(["preview", "workbench.js", "log.view.list"], dir);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.stdout, /^log\.view\.list · first snapshot · 360x240\n[\s\S]*"Survey"[\s\S]*"found 0"/);
    const example = await wb(["preview", "tally/examples/log.js", "list", "--size", "120x50"], dir);
    assert.equal(example.status, 0, example.stdout + example.stderr);
    assert.match(example.stdout, /first snapshot · 120x50/);
    const folder = await wb(["preview", "tally", "list"], dir);
    assert.equal(folder.status, 2);
    assert.match(folder.stderr, /has no previews[\s\S]*remedy: .*examples\/log\.js/);
  });

  test("a mistake in the tree is listed once under its state with its fix, and a layout that throws has no boxes", async () => {
    const dir = await written(`export function layout({ state }, ui) { return state.found ? ui.text(state.nothing.length) : ui.text("x", { color: "#fff" }); }\n${PREVIEWS}`);
    const r = await wb(["preview", "workbench.js", "log.view.list"], dir);
    assert.equal(r.status, 1, r.stderr);
    assert.equal(r.stdout.match(/G004/g)?.length, 1, r.stdout);
    assert.match(r.stdout, /state none[^\n]*\n[\s\S]*errors:\n  G004 text[^\n]*\n    fix: /);
    assert.equal(r.stdout.match(/W001/g)?.length, 1, r.stdout);
    assert.match(r.stdout, /state long[^\n]*\nW001 [^\n]*threw for preview long[^\n]*\n  fix: /);
  });

  test("previews that cannot be read are listed, exit 1", async () => {
    const dir = await written(`${LAYOUT}export const previews = { a: {} };\n`);
    const r = await wb(["preview", "tally", "list"], dir);
    assert.equal(r.status, 1, r.stdout + r.stderr);
    assert.match(r.stdout, /W011 [^\n]*preview 'a' has no snapshot/);
  });

  test("--png writes one picture to the file, and more beside it named by state and tab", async () => {
    const dir = await written(LAYOUT + PREVIEWS);
    const one = await wb(["preview", "workbench.js", "list", "--state", "none", "--png", "one.png"], dir);
    assert.equal(one.status, 0, one.stdout + one.stderr);
    assert.match(one.stdout, /^picture +one\.png$/m);
    assert.ok(isPng(join(dir, "one.png")));
    const both = await wb(["preview", "workbench.js", "list", "--png", "all.png"], dir);
    assert.equal(both.status, 1);
    assert.ok(isPng(join(dir, "all-none.png")) && isPng(join(dir, "all-long.png")));
    assert.ok(!existsSync(join(dir, "all.png")));
    assert.match(both.stdout, /^picture +all-long\.png {2}\(problem 1\)$/m);
    const tabbed = await written(`${TABBED}export const previews = { a: { snapshot: {} } };\n`);
    const tabs = await wb(["preview", "workbench.js", "list", "--png=t.png"], tabbed);
    assert.equal(tabs.status, 0, tabs.stdout + tabs.stderr);
    assert.deepEqual(readdirSync(tabbed).filter((f) => f.endsWith(".png")).sort(), ["t-tab2.png", "t.png"]);
  });

  test("--json gives one line with each state's problems, boxes and pictures", async () => {
    const dir = await written(LAYOUT + PREVIEWS);
    const r = await wb(["preview", "workbench.js", "list", "--json", "--png", "p.png"], dir);
    assert.equal(r.status, 1);
    const out = JSON.parse(r.stdout);
    assert.equal(r.stdout.trim().split("\n").length, 1);
    assert.equal(out.ok, true);
    assert.equal(out.result.view, "log.view.list");
    assert.deepEqual(out.result.states.map((/** @type {any} */ s) => [s.name, s.size, s.clean, s.problems.length]), [["none", { width: 200, height: 60 }, true, 0], ["long", { width: 100, height: 60 }, false, 1]]);
    assert.equal(out.result.states[0].root.type, "col");
    assert.deepEqual(out.result.states[1].pictures, ["p-long.png"]);
  });

  test("what is not there is exit 2, listing what there is", async () => {
    const dir = await written(LAYOUT + PREVIEWS);
    const cases = [
      [["preview", "workbench.js", "log.view.nothing"], /there is no view "log\.view\.nothing"[\s\S]*log\.view\.list/],
      [["preview", "workbench.js", "log.view.plate"], /log\.view\.plate is a render view[\s\S]*log\.view\.list/],
      [["preview", "workbench.js", "list", "--state", "empty"], /no preview state "empty"[\s\S]*none, long/],
      [["preview", "workbench.js"], /a target and a view/],
      [["preview", "workbench.js", "list", "--size", "300"], /--size takes <width>x<height>/],
      [["preview", "workbench.js", "list", "--size", "0x10"], /--size takes <width>x<height>/],
      [["preview", "workbench.js", "list", "--png"], /--png takes a file/],
      [["preview", "workbench.js", "list", "--seed", "1"], /preview has no flag --seed/],
      [["preview", "workbench.js", "list", "--png", "nowhere/p.png"], /could not write[\s\S]*remedy: /],
    ];
    for (const [args, message] of /** @type {Array<[string[], RegExp]>} */ (cases)) {
      const r = await wb(args, dir);
      assert.equal(r.status, 2, `${args}: ${r.stdout}${r.stderr}`);
      assert.match(r.stderr, message);
      assert.match(r.stderr, /\nremedy: /);
    }
  });

  test("a target that does not build is exit 4 with why, and one that cannot be read too", async () => {
    const dir = await written(LAYOUT + PREVIEWS);
    writeFileSync(join(dir, "workbench.js"), readFileSync(join(dir, "workbench.js"), "utf8").replace("ground.in.probe.scout", "ground.in.nothing"));
    const unbuilt = await wb(["preview", "workbench.js", "list"], dir);
    assert.equal(unbuilt.status, 4, unbuilt.stdout + unbuilt.stderr);
    assert.match(unbuilt.stdout, /B003/);
    assert.match(unbuilt.stderr, /does_not_build/);
    const gone = await wb(["preview", "gone.js", "list"], dir);
    assert.equal(gone.status, 4);
    assert.match(gone.stderr, /source_unreadable/);
  });

  test("help says what preview does, from the primer and the verb", async () => {
    const dir = await written(LAYOUT);
    assert.match((await wb([], dir)).stdout, /wb preview <target> <view>/);
    const help = await wb(["preview", "--help"], dir);
    assert.equal(help.status, 0);
    for (const flag of ["--state", "--size", "--png", "--json", "--wall-guard"]) assert.match(help.stdout, new RegExp(flag));
    assert.equal((await wb(["help", "preview"], dir)).stdout, help.stdout);
  });
});
