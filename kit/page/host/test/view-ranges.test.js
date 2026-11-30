// @ts-nocheck: loaded workbenches are generated, which TypeScript cannot follow here.
// A view's snapshot carries each param's declared range, so a slider is not given a copy of it. Planted in
// examples/render's board, which is no game; its Grammar is loosened so a param can declare part of a range or none.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, reloadText } from "../../../core/load.js";
import { renderDiagnostics } from "../view-check.js";
import { createSession } from "../session.js";
import { withPanel } from "../fixtures/panel-fixture.js";
import { plant } from "../fixtures/render-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const dir = (p) => fileURLToPath(new URL(`../../../../examples/render/${p}`, import.meta.url));

const PARAMS = `.param("tilt", { value: 0, min: -40, max: 40 })
    .param("fine", { value: 0.5, min: 0, max: 1, step: 0.25 })
    .param("free", { value: 1 })
    .param("floor", { value: 1, min: 0 })`;
const SLIDERS = `export function layout(snapshot, ui) {
  return ui.col({}, ...["tilt", "fine"].map((name) =>
    ui.slider({ ...snapshot.ranges[name], value: snapshot.params[name], send: { param: name } })));
}
`;

async function board(text = SLIDERS, params = PARAMS) {
  let pins = await plant(readPackageDir(dir("pins")), "pins.grammar.js", (t) =>
    t.replace('data({ value: "number", min: "number", max: "number" })', 'data({ value: "number", "min?": "number", "max?": "number", "step?": "number" })'));
  pins = await withPanel(pins, { ui: "pins.ui.js", text });
  const glue = readFileSync(dir("workbench.js"), "utf8")
    .replace('.param("tilt", { value: 0, min: -40, max: 40 })', params)
    .replace('board.view.panel, "controls"', 'board.view.panel, board.view.list, "controls"');
  return loadWorkbench({ packages: { pins, tag: readPackageDir(dir("tag")) }, glue: { path: "workbench.js", text: glue } }, env);
}
const errors = (loaded) => loaded.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`);

test("a view's snapshot has each declared range, with its step where declared, and leaves out a param without one", async () => {
  const loaded = await board();
  const session = createSession(loaded, { frame: () => {} });
  const { ranges } = session.viewSnapshot("board", "panel");
  assert.deepEqual(ranges, { tilt: { min: -40, max: 40 }, fine: { min: 0, max: 1, step: 0.25 } });
  assert.ok(Object.isFrozen(ranges) && Object.isFrozen(ranges.tilt));
  assert.deepEqual(session.viewSnapshot("board", "list").ranges, ranges);
  // a part with no params still has the object
  assert.deepEqual(session.viewSnapshot("plate", "plate").ranges, {});
});

test("a panel that sends to a param over the range the snapshot gives passes the load check", async () => {
  assert.deepEqual(errors(await board()), []);
});

test("an edited text's range is the snapshot's", async () => {
  const loaded = await board();
  const next = await reloadText(loaded, loaded.source.replace("min: -40, max: 40", "min: -10, max: 10"), env);
  // the board's render view copies the range by hand, so only it is refused
  assert.deepEqual(errors(next).filter((l) => l.includes("board.view.list")), []);
  assert.match(errors(next).join("\n"), /W009 board\.view\.panel:/);
  assert.deepEqual(createSession(next, { frame: () => {} }).viewSnapshot("board", "list").ranges.tilt, { min: -10, max: 10 });
});
