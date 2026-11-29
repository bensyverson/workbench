// An anchored edge on a picture (README, "Placing a picture"; leaf QqirvU): S251's fix offers an anchor beside fit when
// a layer's input or a Draw wire joins two frames that have extents. This is the older picture path's own case, kept
// out of anchor.test.js (which runs the rest of the edge's claims on a point) so the cut that deletes layers deletes it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { compose, layer } from "../index.js";
import { screen, drawnMaze, GRID, steer } from "../../draw/fixtures/draw-dialects.js";

/** @param {any[]} ds */
const codes = (ds) => ds.filter((d) => d.severity === "error").map((d) => d.code);

test("S251 on a picture onto a picture whose frames both have extents offers an anchor beside fit", () => {
  const big = /** @type {any} */ (screen()("big")).size({ width: 192, height: 128 });
  const hud = /** @type {any} */ (screen((d) => { d.name = "hudscreen"; })("hud")).size({ width: 160, height: 24 });
  const ds = compose("c").part(big).part(hud).show(layer("l", big.out.view, hud.out.view)).check();
  assert.deepEqual(codes(ds), ["S251"]);
  assert.match(ds[0].fix, /\.frame\(hud\.frame\.px, big\.frame\.px, \{ scale: 1, anchor: "min" \}\)/);
  assert.match(ds[0].fix, /"fit"/);
  // and on a Draw wire into a part's Draw input
  const level = /** @type {any} */ (drawnMaze()("level")).grid(GRID).control(steer);
  const wired = compose("d").part(level).part(big).wire(level.out.view, big.in.board).show(big).check();
  assert.deepEqual(codes(wired), ["S251"]);
  assert.match(wired[0].fix, /\.frame\(level\.frame\.cell, big\.frame\.px, \{ scale: 1, anchor: "min" \}\)/);
});
