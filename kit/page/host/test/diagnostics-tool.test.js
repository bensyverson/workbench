// @ts-nocheck: reaches into the examples' loaded records and a panel's boxes.
// The diagnostics tool (examples/survey/diagnostics): a package the survey, which is no game, places by name. Its
// preview states lay out with no browser, grouped by source with errors first, and a press reveals only what has a
// file and a line.
import { test } from "node:test";
import assert from "node:assert/strict";
import { ui, inspect, sendsOf } from "../../../panel/index.js";
import { checkTool, PREVIEW_SIZE } from "../../../view/index.js";
import { survey, surveyPackages, SURVEY } from "./examples-fixture.js";

// by URL: examples/survey is not type-checked, and a literal path would pull the package's file into the check
const { layout, previews } = await import(new URL("../../../../examples/survey/diagnostics/list.js", import.meta.url).href);

const d = (source, code, severity, more = {}) => ({ source, code, severity, message: `${code} says`, text: `${code} says`, ...more });
const laid = (diagnostics) => layout({ diagnostics }, ui);
const texts = (node) => [node.text, ...[...node.children, ...node.cells].filter(Boolean).flatMap(texts)].filter(Boolean);

test("the survey places the tool by name, and the load finds nothing wrong with it or its previews", async () => {
  assert.ok(SURVEY.packages.includes("diagnostics"));
  const w = await survey();
  const tool = w.packages.find((p) => p.name === "diagnostics").loaded.tool;
  assert.deepEqual(tool.reads, ["diagnostics"]);
  assert.deepEqual(tool.acts, ["reveal"]);
  assert.ok(JSON.stringify(w.composed.layout).includes('"kind":"tool","tool":"diagnostics","view":"problems"'));
  assert.deepEqual(w.diagnostics.filter((x) => /^[WG]\d/.test(x.code)), []);
  assert.deepEqual(checkTool({ view: "diagnostics.view.problems", layout, previews, tool }), []);
  assert.ok("diagnostics.tool.js" in surveyPackages().diagnostics);
});

test("the preview states are an empty list, a mixed one, long messages and a narrow cell, each fitting its cell", () => {
  assert.deepEqual(Object.keys(previews), ["empty", "mixed", "long", "narrow"]);
  for (const [name, state] of Object.entries(previews)) {
    const size = state.size ? { width: state.size[0], height: state.size[1] } : PREVIEW_SIZE;
    const got = inspect(layout(state.snapshot, ui), size);
    assert.deepEqual(got.diagnostics, [], name);
    assert.deepEqual(got.problems, [], name);
  }
  assert.ok(previews.narrow.size[0] < PREVIEW_SIZE.width);
});

test("an empty list says there is nothing wrong", () => {
  assert.match(texts(laid([])).join("\n"), /No problems/);
  assert.deepEqual(sendsOf(laid([])), []);
});

test("one scrolling column, grouped by source with each group's errors first and a group with an error first", () => {
  const node = laid([
    d("run", "N1", "warning"),
    d("composition", "S2", "warning"),
    d("package tally", "W3", "error"),
    d("composition", "S4", "error"),
  ]);
  assert.equal(node.type, "col");
  assert.equal(node.props.scroll, true);
  const said = texts(node).filter((t) => /^(run|composition|package tally|N1|S2|W3|S4)$/.test(t));
  assert.deepEqual(said, ["composition", "S4", "S2", "package tally", "W3", "run", "N1"]);
});

test("each says its code, message and fix, wrapped", () => {
  const node = laid([d("composition", "S120", "warning", { message: "nothing wires it", fix: "wire it" })]);
  const all = texts(node);
  assert.ok(all.includes("S120"));
  assert.ok(all.includes("nothing wires it"));
  assert.ok(all.some((t) => t.includes("wire it") && t.startsWith("fix:")));
  const find = (n, text) => (n.text === text ? n : [...n.children, ...n.cells].filter(Boolean).map((c) => find(c, text)).find(Boolean));
  assert.equal(find(node, "nothing wires it").props.wrap, true);
});

test("a press reveals only what has both a file and a line", () => {
  const sends = sendsOf(laid([
    d("composition", "A1", "error", { file: "workbench.js", line: 3 }),
    d("package tally", "A2", "error", { file: "tally/tally.ui.js" }),
    d("run", "A3", "error", { line: 4 }),
    d("host", "A4", "error"),
  ]));
  assert.deepEqual(sends.map((s) => s.send), [{ act: "reveal", with: { file: "workbench.js", line: 3 } }]);
});

test("a list that repeats an entry has no two boxes of one key", () => {
  const same = d("run", "N1", "error", { file: "workbench.js", line: 3 });
  const got = inspect(laid([same, same, same]), PREVIEW_SIZE);
  assert.deepEqual(got.diagnostics, []);
  assert.equal(sendsOf(laid([same, same])).length, 2);
});
