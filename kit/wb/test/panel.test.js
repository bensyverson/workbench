// kit/wb on a workbench with a panel view, which is no game: a survey's tally. What `check` and `show` say of it, and
// the help for the codes a panel's check gives.

import { test } from "node:test";
import assert from "node:assert/strict";
import { check, formatCheck, checkExit, show, formatShow, helpFor } from "../index.js";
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
