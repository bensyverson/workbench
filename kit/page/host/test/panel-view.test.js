// @ts-nocheck: loaded workbenches are generated, which TypeScript cannot follow here.
// A panel view on a loaded workbench (project/2026-11-30-layout-preview-draft.md): the load checks it on the run's
// first frames, its sends judged by the session itself, and again on an edited text. The panels are planted in packages
// that are no game: a survey's tally, and a board with a title, a gain, a toggle and a choice.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, reloadText } from "../../../core/load.js";
import { createCore } from "../../../core/core.js";
import { headless, renderDiagnostics } from "../view-check.js";
import { createSession } from "../session.js";
import { placedViews } from "../view-feed.js";
import { withPanel, PANEL_FILE } from "../fixtures/panel-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const folder = (example, names) => {
  const dir = (p) => fileURLToPath(new URL(`../../../../examples/${example}/${p}`, import.meta.url));
  return { packages: Object.fromEntries(names.map((n) => [n, readPackageDir(dir(n))])), glue: { path: "workbench.js", text: readFileSync(dir("workbench.js"), "utf8") } };
};
const SURVEY = folder("survey", ["diagnostics", "rover", "site", "tally"]);
const BOARD = folder("render", ["pins", "tag"]);

/** The survey with a panel on its tally, placed beside what it shows. */
async function survey(text, { glue = (t) => t.replace('{ share: 1, cell: "controls" }', '{ share: 1, cell: log.view.list }') } = {}) {
  const tally = await withPanel(SURVEY.packages.tally, { ui: "tally.ui.js", text });
  return loadWorkbench({ packages: { ...SURVEY.packages, tally }, glue: { ...SURVEY.glue, text: glue(SURVEY.glue.text) } }, env);
}
/** The board with a panel that sends, placed as a tab. */
async function board(text, glue = (t) => t) {
  const pins = await withPanel(BOARD.packages.pins, { ui: "pins.ui.js", text });
  const loaded = await loadWorkbench({ packages: { ...BOARD.packages, pins }, glue: { ...BOARD.glue, text: glue(BOARD.glue.text.replace('board.view.panel, "controls"', 'board.view.panel, board.view.list, "controls"')) } }, env);
  return { loaded, pins };
}
const found = (loaded) => loaded.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`);
const TALLY = `export function layout({ state }, ui) {
  return ui.col({ pad: 8 }, ui.text(state.title, { bold: true }), ui.piece.field("found", String(state.found)), ui.piece.field("points", String(state.points)));
}
export const previews = { none: { size: [200, 100], snapshot: { state: { title: "Survey", found: 0, points: 0, left: 5 } } } };
`;
const panel = (body) => `export function layout(snapshot, ui) {\n  return ${body};\n}\n`;

test("a sound panel loads with nothing to say, and is placed as a view that is a panel", async () => {
  const loaded = await survey(TALLY);
  assert.deepEqual(found(loaded), []);
  const leaf = placedViews(loaded.composed.layout).find((v) => v.view === "list");
  assert.deepEqual([leaf.panel, leaf.module, leaf.element, leaf.label, leaf.frame], [`./${PANEL_FILE}`, `./${PANEL_FILE}`, null, "List", null]);
});

test("the load lists a layout that throws, returns no node or is not pure, under its package and file", async () => {
  for (const [body, code] of [["snapshot.state.nothing.length", "W001"], ['"<p/>"', "W002"], ["ui.text(String(Math.random()))", "W006"]]) {
    const loaded = await survey(panel(body));
    const [d] = loaded.diagnostics.filter((x) => x.code === code);
    assert.ok(d, `${code}: ${found(loaded)}`);
    assert.equal(d.source, "package tally");
    assert.equal(d.file, PANEL_FILE);
    assert.ok(d.fix);
    assert.match(d.message, /log\.view\.list/);
  }
});

test("the load lists G diagnostics, previews that cannot be read, a preview that does not lay out, and a layout that is no function", async () => {
  assert.match(found(await survey(panel('ui.text("x", { color: "#123456" })'))).join("\n"), /^G004 log\.view\.list/);
  assert.match(found(await survey(`${panel('ui.text("x")')}export const previews = { a: {} };\n`)).join("\n"), /^W011 log\.view\.list's preview 'a' has no snapshot/);
  assert.match(found(await survey(`${panel('ui.text(snapshot.state.title)')}export const previews = { bare: { snapshot: {} } };\n`)).join("\n"), /^W001 .*for preview bare/);
  assert.match(found(await survey("export const layout = 3;\n")).join("\n"), /^W008 log\.view\.list's module has no layout export/);
  assert.match(found(await survey("export function layout() {}\nthrow new Error(\"boom\");\n")).join("\n"), /W008 .*did not load: boom/);
});

test("a panel's sends are judged by the host's own judge: what it takes passes", async () => {
  const sound = panel(`ui.col({},
    ui.slider({ min: 0, max: 1, step: 0.25, value: snapshot.state.gain, send: { control: "gain" } }),
    ui.button("hard", { send: { control: "mode", value: { value: "hard" } } }),
    ui.button("on", { send: { control: "on", value: { value: true } } }),
    ui.slider({ min: -40, max: 40, value: 0, send: { param: "tilt" } }),
    ui.button("level", { send: { param: "tilt", value: 0 } }),
    ui.button("move", { send: { edit: "arg.board.pin#0:0.at", value: [10, 10] } }))`);
  assert.deepEqual(found((await board(sound)).loaded), []);
});

test("W009 with the host's own code: a value out of range, an option there is not, an argument that is not there", async () => {
  const cases = [
    ['ui.slider({ min: 0, max: 2, step: 1, value: 0, send: { control: "gain" } })', /^W009 .*slider.*"value":2.*N012/],
    ['ui.button("loud", { send: { control: "mode", value: { value: "loud" } } })', /^W009 .*button.*"loud".*N012/],
    ['ui.button("far", { send: { param: "tilt", value: 100 } })', /^W009 .*N008/],
    ['ui.slider({ min: -50, max: 40, value: 0, send: { edit: "param.tilt" } })', /^W009 .*N008/],
    ['ui.button("gone", { send: { edit: "arg.board.pin#9:0.at", value: [1, 1] } })', /^W009 .*H011/],
  ];
  for (const [body, message] of cases) {
    const lines = found((await board(panel(body))).loaded);
    assert.equal(lines.length, 1, `${body}: ${lines}`);
    assert.match(lines[0], message);
  }
});

test("an edited text is checked again, and what the old text's check said is replaced", async () => {
  const body = 'ui.col({}, ui.slider({ min: -40, max: 40, value: 0, send: { param: "tilt" } }))';
  const { loaded } = await board(panel(body));
  assert.deepEqual(found(loaded), []);
  const narrower = loaded.source.replace("min: -40, max: 40", "min: -10, max: 10");
  const next = await reloadText(loaded, narrower, env);
  assert.match(found(next).filter((l) => l.includes("board.view.list")).join("\n"), /^W009 board\.view\.list.*N008/);
  assert.deepEqual(found(await reloadText(next, loaded.source, env)), []);
});

test("a panel's text put in force lists its own check, not the earlier text's too", async () => {
  const { pins, loaded } = await board(panel('ui.col({}, ui.slider({ min: -40, max: 40, value: 0, send: { param: "tilt" } }))'));
  const core = createCore({ env, requestFrame: headless().requestFrame, createSession });
  core.add({ packages: { ...BOARD.packages, pins }, glue: { path: "workbench.js", text: loaded.source } });
  await core.open();
  const refused = () => core.diagnostics().filter((d) => d.code === "W009" && d.message.startsWith("board.view.list"));
  assert.deepEqual(refused(), []);
  assert.equal((await core.apply(loaded.source.replace("min: -40, max: 40", "min: -10, max: 10"))).ok, true);
  assert.equal(refused().length, 1);
  assert.equal((await core.undo()).ok, true);
  assert.deepEqual(refused(), []);
  core.run.stop();
});

test("an in-place edit replaces a G diagnostic with the new check's, as it does a W, and a package's own stands", async () => {
  const codes = ["G004", "W001", "G002"];
  const renderCheck = async () => [{ code: codes.shift(), severity: "warning", message: "board", fix: "", view: { pkg: { label: "pins" }, module: "./x.js" } }];
  const core = createCore({ env: { ...env, renderCheck }, requestFrame: headless().requestFrame, createSession });
  // the planted pins, as every board here: a data: module is cached by its text, so loading the unplanted ones would
  // give a later test's board their views
  const { pins, loaded } = await board(panel('ui.text("x")'));
  // a package that does not load, which the workbench file does without: no run, and no check, until an Apply
  core.add({ packages: { ...BOARD.packages, pins, broken: { "wb-package.json": "{" } }, glue: { path: "workbench.js", text: loaded.source } });
  await core.open();
  const own = () => core.diagnostics().filter((d) => d.source === "package broken").map((d) => d.text);
  const said = own();
  assert.ok(said.length > 0);
  const checked = () => core.diagnostics().filter((d) => /^[WG]\d/.test(d.code)).map((d) => d.code);
  for (const [n, code] of ["G004", "W001", "G002"].entries()) {
    const run = core.run;
    assert.equal((await core.apply(`${"// a note\n".repeat(n + 1)}${loaded.source}`)).ok, true);
    if (n) assert.equal(core.run, run, "put in force in place");
    assert.deepEqual(checked(), [code]);
    assert.deepEqual(own(), said);
  }
  core.run.stop();
});

test("S405: a panel cannot be stacked, and the fix says where it goes instead", async () => {
  const loaded = await survey(TALLY, { glue: (t) => t.replace("log.view.plate]", "log.view.plate, log.view.list]") });
  const [d] = loaded.diagnostics.filter((x) => x.code === "S405");
  assert.match(d.message, /log\.view\.list is stacked and is a panel/);
  assert.match(d.fix, /beside the stack/);
});

test("W009 for a Control no wire carries to the part names the input, in a panel and in a render view", async () => {
  const button = panel('ui.button("hard", { send: { control: "mode", value: { value: "hard" } } })');
  const { loaded } = await board(button, (t) => t.replace(".wire(board.out.gain, plate.in.n)", ".wire(board.out.gain, plate.in.n).hide(board.in.mode)"));
  const refused = loaded.diagnostics.filter((d) => d.code === "W009");
  assert.deepEqual(refused.map((d) => d.message.split(/[ :]/)[0]).sort(), ["board.view.list's", "board.view.panel"]);
  for (const d of refused) {
    assert.match(d.message, /N013 no wire carries it to board from the page \(<board>\.in\.mode is hidden, or fed by another wire\)/);
    assert.match(d.fix, /\.hide\(<board>\.in\.mode\)/);
  }
});
