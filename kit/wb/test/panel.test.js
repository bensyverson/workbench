// kit/wb on a workbench with a panel view, which is no game: a survey's tally. What `check` and `show` say of it, and
// the help for the codes a panel's check gives.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { check, formatCheck, checkExit, show, formatShow, helpFor, preview, formatPreview, previewExit } from "../index.js";
import { ENV } from "../../../scripts/wb/env.js";
import { readPackageDir } from "../../../scripts/pkg/dir.js";
import { surveyWithPanel } from "../../../scripts/wb/test/panel-fixture.js";
import { withPanel } from "../../page/host/fixtures/panel-fixture.js";
import { plant } from "../../page/host/fixtures/render-fixture.js";

const QUIET = `export function layout({ state }, ui) { return ui.col({}, ui.text(state.title), ui.text(String(state.found))); }\n`;
// sound on the load check's first frames, and broken later in the run
const LATE = `export function layout({ T, state }, ui) { return T > 1 ? "late" : ui.col({}, ui.text(state.title)); }\n`;

test("check lays a panel out through the play, and lists it as a panel that was checked", async () => {
  const report = await check(await surveyWithPanel(QUIET), {}, ENV);
  assert.deepEqual(report.diagnostics, []);
  assert.deepEqual(report.plays[0].views.filter((v) => v.address === "log.view.list"), [{ address: "log.view.list", kind: "panel", checked: true }]);
  assert.equal(checkExit(report), 0);
});

test("check finds a panel that goes wrong only later in the run, once, in its package's file", async () => {
  const report = await check(await surveyWithPanel(LATE), {}, ENV);
  const [d, ...more] = report.diagnostics;
  assert.deepEqual(more, []);
  assert.equal(d.code, "W002");
  assert.equal(d.view, "log.view.list");
  assert.equal(d.file, "tally/panel.js");
  assert.match(formatCheck(report), /W002 /);
  assert.equal(checkExit(report), 1);
});

test("show names a panel view as a panel", async () => {
  const shown = await show(await surveyWithPanel(QUIET), ENV);
  assert.deepEqual(shown.parts.find((p) => p.name === "log")?.views.map((v) => v.kind), ["panel", "render"]);
  assert.match(formatShow(shown), /view +log\.view\.list +panel/);
});

test("help says what a panel's codes mean", () => {
  assert.match(helpFor("G004") ?? "", /color literal[\s\S]*kit\/panel/);
  assert.match(helpFor("w011") ?? "", /previews/);
});

/**
 * examples/render (a board of pins, no game) with one of its pins package's files replaced or added by `change`.
 * @param {(pins: any) => Promise<any>} change @param {(glue: string) => string} [glue]
 */
async function board(change, glue = (t) => t) {
  const folder = (/** @type {string} */ name) => fileURLToPath(new URL(`../../../examples/render/${name}`, import.meta.url));
  const packages = { pins: await change(readPackageDir(folder("pins"))), tag: readPackageDir(folder("tag")) };
  return { glue: { path: "workbench.js", text: glue(readFileSync(folder("workbench.js"), "utf8")) }, packages, roots: { pins: "pins", tag: "tag" } };
}

// the host's refusal names the instant it judged at, which the load's frames and the play's do not share
test("check lists once a send the host refuses from after the first instant, of a panel and of a render view", async () => {
  const button = 'ui.button("loud", { send: { control: "mode", value: { value: "loud" } } })';
  const panel = await board((pins) => withPanel(pins, { ui: "pins.ui.js", text: `export function layout({ T }, ui) { return T > 0 ? ${button} : ui.text("a"); }\n` }));
  const markup = `<button id="x-a" wb-control="mode" wb-value='{"value":"loud"}'>loud</button>`;
  const render = await board((pins) => plant(pins, "pins-panel.js", () => `export function render({ T }) { return T > 0 ? ${JSON.stringify(markup)} : "<p>a</p>"; }\n`));
  for (const [source, view] of /** @type {const} */ ([[render, "board.view.panel"], [panel, "board.view.list"]])) {
    const report = await check(source, {}, ENV);
    const refused = report.diagnostics.filter((d) => d.code === "W009" && d.message.startsWith(view));
    assert.equal(refused.length, 1, report.diagnostics.map((d) => d.message).join("\n"));
  }
});

const TABS = (/** @type {number} */ n) => `ui.tabs({ labels: Array.from({ length: ${n} }, (_, i) => String(i)) }, ...Array.from({ length: ${n} }, () => ui.text("a")))`;
const tabbed = (/** @type {number} */ n, /** @type {string[]} */ states) => surveyWithPanel(`export function layout(s, ui) { return ${TABS(n)}; }
export const previews = { ${states.map((s) => `"${s}": { size: [20, 40], snapshot: {} }`).join(", ")} };\n`);

test("preview gives no two pictures one file name, whatever the states are called", async () => {
  // a's second tab and a state named for it; two names a file system may read as one
  const previewed = await preview(await tabbed(2, ["a", "a-tab2", "A"]), { view: "log.view.list", png: "o.png" }, ENV);
  assert.deepEqual(previewed.states.map((s) => s.pictures), [["o-a.png", "o-a-tab2.png"], ["o-a-tab2-2.png", "o-a-tab2-tab2.png"], ["o-A-2.png", "o-A-tab2-3.png"]]);
  assert.equal(new Set(previewed.files.map((f) => f.path.toLowerCase())).size, 6);
  assert.deepEqual(previewed.files.map((f) => f.path), previewed.states.flatMap((s) => s.pictures));
});

test("preview says which tabs have no picture", async () => {
  const previewed = await preview(await tabbed(34, ["a"]), { view: "log.view.list", png: "o.png" }, ENV);
  assert.equal(previewed.files.length, 32);
  assert.deepEqual(previewed.states[0].undrawn, ["tab33", "tab34"]);
  assert.match(formatPreview(previewed), /^not drawn 2 tabs: tab33, tab34 \(a state gets at most 32 pictures; the text above covers every tab\)$/m);
  // the limit is each state's, so a panel with two states can give more
  const both = await preview(await tabbed(34, ["a", "b"]), { view: "log.view.list", png: "o.png" }, ENV);
  assert.deepEqual(both.states.map((s) => s.pictures.length), [32, 32]);
  const few = await preview(await tabbed(2, ["a"]), { view: "log.view.list", png: "o.png" }, ENV);
  assert.equal(few.states[0].undrawn, undefined);
  assert.doesNotMatch(formatPreview(few), /not drawn/);
});

// sound on the run's first snapshot, which a preview lays out, and wrong on a later one the load check also sees
const AFTER_FIRST = [
  ["W001", `ui.text(T > 0 ? state.nothing.x : "a")`],
  ["W006", `ui.text(T > 0 ? String(Math.random()) : "a")`],
  ["G004", `ui.text("a", { color: T > 0 ? "#fff" : "ink" })`],
];

test("preview of a first snapshot keeps what the load found on a later one, and does not exit 0", async () => {
  for (const [code, body] of AFTER_FIRST) {
    const previewed = await preview(await surveyWithPanel(`export function layout({ T, state }, ui) { return ${body}; }\n`), { view: "log.view.list" }, ENV);
    assert.equal(previewed.states[0].clean, true, `${code}: the first snapshot is sound`);
    assert.deepEqual(previewed.diagnostics.map((d) => d.code), [code]);
    assert.equal(previewExit(previewed), 1, code);
  }
});

test("preview says once what is wrong on the first snapshot itself", async () => {
  const previewed = await preview(await surveyWithPanel(`export function layout(s, ui) { return ui.text("a", { color: "#fff" }); }\n`), { view: "log.view.list" }, ENV);
  assert.deepEqual(previewed.diagnostics, []);
  assert.deepEqual(previewed.states[0].diagnostics.map((d) => d.code), ["G004"]);
  assert.equal(previewExit(previewed), 1);
});

test("preview of a first snapshot gives the layout the declared ranges", async () => {
  const text = `export function layout({ ranges }, ui) { return ui.text("tilt " + ranges.tilt.min + " to " + ranges.tilt.max); }\n`;
  const panel = await board((pins) => withPanel(pins, { ui: "pins.ui.js", text }), (t) => t.replace('board.view.panel, "controls"', 'board.view.panel, board.view.list, "controls"'));
  const previewed = await preview(panel, { view: "board.view.list" }, ENV);
  assert.match(formatPreview(previewed), /tilt -40 to 40/);
  assert.equal(previewExit(previewed), 0);
});
