// kit/wb on a workbench with a panel view, which is no game: a survey's tally. What `check` and `show` say of it, and
// the help for the codes a panel's check gives.

import { test } from "node:test";
import assert from "node:assert/strict";
import { check, formatCheck, checkExit, show, formatShow, helpFor, preview, previewExit } from "../index.js";
import { ENV } from "../../../scripts/wb/env.js";
import { surveyWithPanel } from "../../../scripts/wb/test/panel-fixture.js";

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
