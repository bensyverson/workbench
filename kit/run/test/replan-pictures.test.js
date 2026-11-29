// The re-plan on rebuild, for pictures (kit/compose README, "An anchored edge" ▸ "How kit/run sees a rebuilt extent";
// leaves Wd9nH5 and QqirvU): the page's box and a layered picture's placement follow a rebuilt extent. These are of the
// older picture path (pageView's box and list, a layer), split from replan.test.js, whose tests stand on points and
// Events; this file goes with the cut that deletes layers.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, pageView } from "../index.js";
import { defineRuntime } from "../../define/index.js";
import { compose, layer } from "../../compose/index.js";
import { drawnMaze, screen, GRID } from "../../draw/fixtures/draw-dialects.js";
import { mazeStep } from "./helpers.js";

/** The seams maze's cell extent for a grid. @param {string[]} g */
const cells = (g) => ({ min: [-0.5, -0.5], max: [g[0].length - 0.5, g.length - 0.5] });

// pictures: the drawn maze in cells (its extent follows its grid) and a 40 by 32 screen in pixels, 8 pixels a cell
const WIDE = ["#######", "#.c...#", "#######"];
/** @param {(c: any, h: { level: any, scr: any }) => any} glue */
function pictures(glue) {
  const mg = drawnMaze(), sg = screen();
  const coinsOf = (/** @type {string[]} */ grid) => grid.flatMap((row, y) => [...row].flatMap((ch, x) => (ch === "c" ? [{ x, y }] : [])));
  const runtimes = [
    defineRuntime(mg, { clock: () => ({ tick: 1 / 8 }), init: (/** @type {any} */ r) => ({ t: 0, score: 0, player: { x: 1, y: 1 }, home: [1, 1], grid: r.grid, coins: coinsOf(r.grid) }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => { const n = mazeStep(s, ctx); return { ...n, coins: coinsOf(n.grid) }; }, events: { out: { picked: 8 } } }),
    defineRuntime(sg, { clock: () => ({ tick: 1 / 8 }), init: () => ({ t: 0 }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => ({ t: s.t + ctx.dt }) }),
  ];
  const still = "(pl, pad) => { pl.dx = 0; }";
  const level = /** @type {any} */ (mg("level")).grid(GRID).control(still);
  const scr = /** @type {any} */ (sg("scr")).size({ width: 40, height: 32 });
  const composed = glue(compose("pictures").part(level).part(scr), { level, scr }).build({ runtimes });
  const wide = /** @type {any} */ (mg("level")).grid(WIDE).control(still).build();
  return { composed, runtimes, rebuildAt: (/** @type {number} */ T) => [{ kind: "rebuild", T, part: "level", record: wide }] };
}

test("Wd9nH5: the page box follows a rebuild that changes the shown part's extent", () => {
  const { composed, runtimes, rebuildAt } = pictures((c, { level }) => c.show(level));
  const run = createRun(composed, { runtimes, inputs: rebuildAt(0.2) });
  assert.deepEqual(pageView(run, composed, runtimes).box, cells(GRID));
  run.runUntil(0.5);
  assert.deepEqual(pageView(run, composed, runtimes).box, cells(WIDE));
});

test("an anchored picture follows a rebuilt extent: the screen in the level's top-right corner moves with the level's width", () => {
  const { composed, runtimes, rebuildAt } = pictures((c, { level, scr }) => c.frame(scr.frame.px, level.frame.cell, { scale: 1 / 8, anchor: ["max", "min"] }).show(layer("top", level.out.view, scr.out.view)));
  const run = createRun(composed, { runtimes, inputs: rebuildAt(0.2) });
  const textAt = () => /** @type {any} */ (pageView(run, composed, runtimes).list.find((op) => op.op === "text")).at;
  // the screen's text at (0, 24) px is 1/8 of that in cells, from the screen's box placed at the level's max x, min y
  assert.deepEqual(textAt(), [-0.5, 2.5]);
  run.runUntil(0.5);
  assert.deepEqual(textAt(), [1.5, 2.5]);
});

test("a layer's page box grows to the union of its inputs' placed boxes, and need not start at the origin", () => {
  const corner = pictures((c, { level, scr }) => c.frame(scr.frame.px, level.frame.cell, { scale: 1 / 8, anchor: ["max", "min"] }).show(layer("top", level.out.view, scr.out.view)));
  const run = createRun(corner.composed, { runtimes: corner.runtimes, inputs: corner.rebuildAt(0.2) });
  // the level spans [-0.5, -0.5]..[4.5, 2.5]; the screen, 5 by 4 cells, hangs below it to 3.5
  assert.deepEqual(pageView(run, corner.composed, corner.runtimes).box, { min: [-0.5, -0.5], max: [4.5, 3.5] });
  run.runUntil(0.5);
  assert.deepEqual(pageView(run, corner.composed, corner.runtimes).box, { min: [-0.5, -0.5], max: [6.5, 3.5] }, "and follows the rebuild");
  // a label placed under the bottom picture by the pair form is on the page
  const under = pictures((c, { level, scr }) => c.frame(scr.frame.px, level.frame.cell, { scale: 1 / 8, anchor: { from: ["center", "min"], to: ["center", "max"] } }).show(level.out.view, scr.out.view));
  assert.deepEqual(pageView(createRun(under.composed, { runtimes: under.runtimes }), under.composed, under.runtimes).box, { min: [-0.5, -0.5], max: [4.5, 6.5] });
});
