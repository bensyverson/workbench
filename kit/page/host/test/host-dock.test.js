// @ts-nocheck: layouts are read back through their fields, which the checker cannot follow here.
// The page's own arrangement of the dock (host-dock.js): what it is before a person has made one, with and without the
// Ask view, and that it is a layout the model leaves as it is.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defaultLayout, VIEWS, STORAGE_KEY } from "../host-dock.js";
import { normalize, tilesOf } from "../dock-model.js";

const ALL = Object.values(VIEWS);
const names = (l) => tilesOf(l).map((t) => t.views.join("+"));

test("the default: the workbench large on the left, the run's panes as tabs in a column, Ask on the right", () => {
  const l = defaultLayout(ALL);
  assert.equal(l.root.t, "split");
  assert.equal(l.root.dir, "row");
  assert.deepEqual(names(l), ["workbench", "run+parts+diagnostics+editor", "ask"]);
  assert.ok(l.root.sizes[0] > l.root.sizes[1] && l.root.sizes[0] > l.root.sizes[2], "the workbench is the largest");
  assert.equal(tilesOf(l)[1].active, "run");
});

test("without Ask (no sample) the default has no tile for it", () => {
  const known = ALL.filter((id) => id !== VIEWS.ask);
  assert.deepEqual(names(defaultLayout(known)), ["workbench", "run+parts+diagnostics+editor"]);
});

test("the default is sound as it is: normalize changes nothing of what it holds", () => {
  for (const known of [ALL, ALL.filter((id) => id !== VIEWS.ask)]) {
    const l = defaultLayout(known);
    assert.deepEqual(names(normalize(l, known)), names(l));
    assert.deepEqual(normalize(l, known).closed, []);
  }
});

test("the default of one view is that view's tile, and of none is nothing", () => {
  assert.deepEqual(names(defaultLayout([VIEWS.editor])), ["editor"]);
  assert.equal(defaultLayout([]).root, null);
});

test("the storage key is the page's own", () => {
  assert.match(STORAGE_KEY, /^workbench-kit\./);
});
