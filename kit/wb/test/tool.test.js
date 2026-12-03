// kit/wb on a tool (examples/survey/diagnostics, which the survey, no game, places): `preview` lays out its states with
// no run, `check` holds them to what the tool reads and does, and `show` says what it is and where it is placed.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { preview, formatPreview, previewExit, previewEnvelope, check, formatCheck, checkExit, show, formatShow } from "../index.js";
import { ENV } from "../../../scripts/wb/env.js";
import { readPackageDir } from "../../../scripts/pkg/dir.js";
import { plant } from "../../page/host/fixtures/render-fixture.js";

const SURVEY = fileURLToPath(new URL("../../../examples/survey/", import.meta.url));
const NAMES = ["diagnostics", "rover", "site", "tally"];

/** @returns {Record<string, Record<string, string | Uint8Array>>} */
const read = () => Object.fromEntries(NAMES.map((n) => [n, readPackageDir(`${SURVEY}${n}`)]));
/** The tool's package with its panel replaced. @param {string} [panel] @returns {Promise<any>} */
async function tool(panel) {
  const files = read().diagnostics;
  return panel === undefined ? files : plant(files, "list.js", () => panel);
}
const folder = async (/** @type {string} */ panel = "") => ({ package: { root: "diagnostics", files: await tool(panel || undefined) } });
/** The survey as a composing file's source. @param {{ panel?: string, packages?: object, glue?: (t: string) => string }} [o] */
async function survey(o = {}) {
  const packages = { ...read(), diagnostics: await tool(o.panel), ...o.packages };
  const text = readFileSync(`${SURVEY}workbench.js`, "utf8");
  return { glue: { path: "workbench.js", text: o.glue ? o.glue(text) : text }, packages, roots: Object.fromEntries(NAMES.map((n) => [n, n])) };
}
/** The survey whose tally has no runtime, so it builds and cannot run. */
async function unrunnable(o = {}) {
  const { tally } = read();
  const manifest = JSON.parse(String(tally["wb-package.json"]));
  delete manifest.entry.runtime;
  delete manifest.files["tally.runtime.js"];
  delete tally["tally.runtime.js"];
  tally["wb-package.json"] = JSON.stringify(manifest);
  return survey({ ...o, packages: { tally } });
}

const CLEAN = 'export function layout({ diagnostics }, ui) { return ui.col({}, ui.text(String(diagnostics.length))); }\n';
const previews = (/** @type {string} */ body) => `export const previews = ${body};\n`;
// a preview with a fact the tool does not read, and one whose press does what the tool does not declare
const WRONG = `export function layout({ diagnostics }, ui) { return ui.col({}, diagnostics.length ? ui.button("go", { send: { act: "pause", with: {} } }) : null); }
${previews('{ other: { snapshot: { diagnostics: [], state: 1 } }, press: { snapshot: { diagnostics: [{ source: "run", code: "N1", severity: "error", message: "m", text: "t" }] } } }')}`;
const codes = (/** @type {Array<{ code: string }>} */ list) => list.map((d) => d.code).sort();

test("preview of a tool's folder lays out each state its previews name, by the view's name", async () => {
  const p = await preview(await folder(), { view: "problems" }, ENV);
  assert.deepEqual(p.states.map((s) => s.name), ["empty", "mixed", "long", "narrow"]);
  assert.deepEqual(p.diagnostics, []);
  assert.equal(previewExit(p), 0);
  assert.match(formatPreview(p), /problems · state narrow · 180x480/);
});

test("preview of a composing file takes the tool's address, and works where the workbench cannot run", async () => {
  for (const source of [await survey(), await unrunnable()]) {
    const p = await preview(source, { view: "diagnostics.view.problems", state: "mixed" }, ENV);
    assert.equal(previewEnvelope(p).ok, true);
    assert.equal(p.view, "diagnostics.view.problems");
    assert.deepEqual(p.states.map((s) => s.name), ["mixed"]);
    assert.match(formatPreview(p), /S120/);
  }
});

test("preview holds a tool's previews to what it reads and does, each said once", async () => {
  for (const [source, view] of /** @type {const} */ ([[await folder(WRONG), "problems"], [await survey({ panel: WRONG }), "diagnostics.view.problems"]])) {
    const p = await preview(source, { view }, ENV);
    assert.deepEqual(codes(p.diagnostics), ["W005", "W011"], p.diagnostics.map((d) => d.text).join("\n"));
    assert.equal(p.diagnostics[0].file, "diagnostics/list.js");
    assert.equal(previewExit(p), 1);
  }
});

test("a tool's states come from its previews only: with none it is W011, and no run stands in", async () => {
  for (const [source, view] of /** @type {const} */ ([[await folder(CLEAN), "problems"], [await survey({ panel: CLEAN }), "diagnostics.view.problems"]])) {
    const p = await preview(source, { view }, ENV);
    assert.deepEqual(p.states, []);
    assert.deepEqual(codes(p.diagnostics), ["W011"]);
    assert.equal(previewExit(p), 1);
  }
});

test("preview of a view there is not lists the tool's among the views", async () => {
  await assert.rejects(preview(await survey(), { view: "nothing" }, ENV), /diagnostics\.view\.problems/);
  await assert.rejects(preview(await folder(), { view: "nothing" }, ENV), /panel views: problems/);
});

test("check of a tool's folder checks its previews, and says it is a tool", async () => {
  const clean = await check(await folder(), {}, ENV);
  assert.deepEqual(clean.diagnostics, []);
  assert.equal(checkExit(clean), 0);
  assert.match(formatCheck(clean), /package +diagnostics +a tool: 1 view, its previews checked/);
  const wrong = await check(await folder(WRONG), {}, ENV);
  assert.deepEqual(codes(wrong.diagnostics), ["W005", "W011"]);
  assert.equal(wrong.diagnostics[0].file, "diagnostics/list.js");
  assert.equal(checkExit(wrong), 1);
});

test("check of a composing file that places a tool, running or not, lists its previews' faults once", async () => {
  assert.deepEqual((await check(await survey(), {}, ENV)).diagnostics, []);
  for (const source of [await survey({ panel: WRONG }), await unrunnable({ panel: WRONG })]) {
    const report = await check(source, {}, ENV);
    assert.deepEqual(codes(report.diagnostics.filter((d) => d.severity === "error")), ["W005", "W011"], formatCheck(report));
    assert.equal(checkExit(report), 1);
  }
});

test("check of a composing file that does not build still checks the tool's previews", async () => {
  const report = await check(await survey({ panel: WRONG, glue: (t) => t.replace(".part(log)", ".part(nope)") }), {}, ENV);
  assert.deepEqual(codes(report.diagnostics.filter((d) => d.code.startsWith("W"))), ["W005", "W011"], formatCheck(report));
});

test("show says what a tool is, in a composing file and as a folder", async () => {
  const shown = await show(await survey(), ENV);
  assert.deepEqual(shown.tools, [{ name: "diagnostics", version: "0.1.0", reads: ["diagnostics"], acts: ["reveal"], views: ["diagnostics.view.problems"] }]);
  const rows = formatShow(shown);
  assert.match(rows, /^tool +diagnostics +diagnostics 0\.1\.0: reads diagnostics; acts reveal$/m);
  assert.match(rows, /^ {2}view +diagnostics\.view\.problems +panel$/m);
  const alone = await show(await folder(), ENV);
  assert.match(formatShow(alone), /A tool: it has no Dialect[\s\S]*^- `diagnostics\.view\.problems`: a panel/m);
  assert.doesNotMatch(formatShow(alone), /^view /m, "the reference lists the view, once");
});
