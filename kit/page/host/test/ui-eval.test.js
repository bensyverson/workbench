// A UI with tiles, read against its run's state: the values are kit/define's compiled UI's (ui.compile), the sweep
// kit/page's; the host shows them as text and keeps the plot histories. On the kiln fixture (test/tiles-fixture.js:
// neither a game nor a founding example), which declares one of each tile component and has no picture.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun } from "../../../run/index.js";
import { sweepRuns } from "../../index.js";
import { loadPreset } from "../../../core/load.js";
import { shownTiles, shown, paramValues, SeriesStore, numberPaths, readPath } from "../ui-eval.js";
import { kilnPackage } from "./tiles-fixture.js";
import { renderDiagnostics } from "../view-check.js";

const kit = (/** @type {string} */ p) => new URL(`../../../${p}`, import.meta.url).href;
/** @type {import("../../../core/load.js").LoadEnv} */
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};

async function firing() {
  const w = await loadPreset({ packages: { kiln: await kilnPackage() }, package: "kiln", example: "examples/firing.js" }, env);
  assert.deepEqual(w.diagnostics, []);
  const run = createRun(w.composed, { runtimes: w.runtimes });
  run.runUntil(1);
  const ui = w.packages[0].loaded.ui;
  const record = w.composed.parts[0].record;
  const compiled = ui.compile(record);
  assert.deepEqual(compiled.diagnostics, [], "the kiln's UI lowers against the example");
  return { w, run, ui, record, compiled, state: run.state("firing"), $: paramValues(record) };
}

test("tiles evaluate through the kit and show as text: stat, check, table, plot, runs and text", async () => {
  const { compiled, state, $ } = await firing();
  const tiles = shownTiles(compiled.evaluate(state, $).tiles);
  assert.deepEqual(tiles.map((t) => t.id), ["health", "sweep"]);
  const [temp, time, check, table, plot] = tiles[0].body;
  assert.equal(temp.kind, "stat");
  assert.ok(state.temp > 50, "a second at 60 degrees a second");
  assert.equal(Number(temp.text), Number(state.temp.toFixed(3)));
  assert.equal(time.unit, "s");
  assert.equal(check.ok, state.temp < state.cap);
  assert.deepEqual(table.columns, ["name", "temp", "share"]);
  assert.equal(table.rows.length, state.zones.length);
  assert.equal(table.rows.length, 2);
  assert.ok(table.rows.every((/** @type {unknown[]} */ r) => r.every((x) => typeof x === "string")), "cells are text");
  assert.equal(plot.y, state.temp);
  assert.equal(tiles[1].body[0].kind, "text");
  assert.equal(tiles[1].body[1].kind, "runs");
});

test("a shown component keeps the kit's error, and a number shows to three places", () => {
  assert.deepEqual(shown({ kind: "stat", label: "n", error: "L002 boom", code: "L002" }), { kind: "stat", label: "n", error: "L002 boom" });
  assert.deepEqual(shown({ kind: "stat", label: "n", value: 1 / 3, max: 2, bad: false }), { kind: "stat", label: "n", text: "0.333", unit: "", max: "2", bad: false });
});

test("a runs tile sweeps the param, clamped, from fresh runs (kit/page's sweepRuns)", async () => {
  const { w, compiled, state, $ } = await firing();
  const spec = /** @type {any} */ (compiled.evaluate(state, $).tiles[1].body[1]);
  const r = await sweepRuns({ composed: w.composed, runtimes: w.runtimes, part: "firing", spec: { ...spec, steps: 3, seconds: 1, to: 1000 }, compiled });
  assert.equal(r.error, undefined);
  assert.deepEqual(r.points.map((p) => p.x), [0, 400, 400]);
  assert.ok(r.points[2].y > r.points[0].y);
});

test("params and annotations resolve", async () => {
  const { compiled, state, record } = await firing();
  assert.deepEqual(paramValues(record, { heat: 350 }), { heat: 350, draft: 0 });
  assert.deepEqual(compiled.annotation("params", "heat", state, { heat: 350, draft: 0 }), { tone: "dim", badge: "hot" });
  assert.deepEqual(compiled.annotation("params", "draft", state, { heat: 1, draft: 0 }), { tone: "dim" });
});

test("traces: the numbers outside lists, and a series store that follows a rewind", () => {
  assert.deepEqual(numberPaths({ t: 1, bounds: { width: 2 }, list: [1, 2], s: "x", n: null }), ["t", "bounds.width"]);
  assert.equal(readPath({ a: { b: 4 } }, "a.b"), 4);
  const s = new SeriesStore();
  for (const T of [0, 1, 2, 3]) s.add("k", T, T * 10, 2);
  assert.deepEqual(s.get("k").map((p) => p.T), [1, 2, 3]);
  s.add("k", 2, 99, 2);
  assert.deepEqual(s.get("k").map((p) => [p.T, p.y]), [[1, 10], [2, 99]]);
});
