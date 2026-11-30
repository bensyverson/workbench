// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// A tool placed by a workbench's page tree (project/2026-11-30-tool-package-draft.md, "Placing it"). The part beside
// it is a lens bench, and the tool a lesson's errors list: neither is a game.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineUI, defineTool } from "../../define/index.js";
import { lens } from "../../define/fixtures/controls-dialects.js";
import { composedOf } from "../index.js";
import { check, codes, errors, spokenInItsOwnWords, workbench } from "./helpers.js";

const errorList = defineTool("errorlist", { reads: ["diagnostics"], views: { list: { panel: "./list.js", label: "Errors" }, all: { panel: "./all.js" } } });

function parts() {
  const L = lens();
  const b = L("b").surface({ radius: 10, gap: 1 });
  defineUI(L, { views: { bench: { element: "lens-bench", module: "./bench.js", frame: "px" }, over: { element: "lens-over", module: "./over.js", frame: "px" } } });
  return { b, w: () => workbench("lesson").part(b) };
}
const record = (w) => composedOf(w.build()).composed;
const refused = (w) => errors(check(w));
const row = (...cells) => ({ dir: "row", items: cells.map((cell) => ({ share: 1, cell })) });

test("tool.view.<view> is a cell: its leaf names the tool, the view, its label and its panel", () => {
  const { b, w } = parts();
  const wb = w().show(row(b.view.bench, { tabs: [errorList.view.list, errorList.view.all, "diagnostics"] }));
  assert.deepEqual(refused(wb), []);
  const r = record(wb);
  assert.deepEqual(r.layout.items[1].items, [
    { kind: "tool", tool: "errorlist", view: "list", label: "Errors", panel: "./list.js" },
    { kind: "tool", tool: "errorlist", view: "all", label: "all", panel: "./all.js" },
    { kind: "generated", name: "diagnostics" },
  ]);
  assert.deepEqual(r.parts.map((p) => p.name), ["b"], "a tool is not a part");
  assert.deepEqual(r.wires, []);
});

test("a tool alone is a layout", () => {
  const { w } = parts();
  const wb = w().show(errorList.view.list);
  assert.deepEqual(refused(wb), []);
  assert.equal(record(wb).layout.kind, "tool");
  assert.equal(record(wb).show, null);
});

test("S405: a view the tool lacks, a view placed twice, a tool in a stack, a tool named as a part is", () => {
  const { b, w } = parts();
  const twin = defineTool("b", { views: { list: { panel: "./list.js" } } });
  for (const [cell, says] of [
    [errorList.view.nope, /errorlist\.view\.nope.*list, all/s],
    [row(errorList.view.list, errorList.view.list), /errorlist\.view\.list is placed twice/],
    [{ stack: [b.view.bench, errorList.view.list] }, /tool.*stack/s],
    [row(b.view.bench, twin.view.list), /'b'.*part/s],
  ]) {
    const ds = refused(w().show(cell));
    assert.deepEqual(codes(ds), ["S405"], String(says));
    assert.match(`${ds[0].message}\n${ds[0].tip}`, says);
  }
});

test("a tool is no part and no cell by itself: .part and a bare tool are B004 and say what to write", () => {
  const { b, w } = parts();
  const handed = refused(w().part(errorList).show(b));
  assert.deepEqual(codes(handed), ["B004"]);
  assert.match(`${handed[0].message}\n${handed[0].tip}`, /a tool \(errorlist\).*errorlist\.view\.<view>/s);
  const bare = refused(w().show(errorList));
  assert.deepEqual(codes(bare), ["B004"]);
});

test("nothing of it is said in the retired language", () => { spokenInItsOwnWords(); });
