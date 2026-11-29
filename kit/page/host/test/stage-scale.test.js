// Leaf 3y7dmG: the stage canvas was backed at the frame size, one unit a pixel, and stretched with pixelated CSS,
// which suits Game Boy pixel art and nothing else (a lens's rays came out soft and blocky). The canvas is now backed
// at its CSS size times devicePixelRatio and draws through a frame-units scale; only a renderer profile that asks
// for whole pixels (`pixels`, the Game Boy's) keeps the old one-unit-a-pixel backing. A pointer and a Grip map
// between the client and stage units by the stage's size, never by the backing.
import { test } from "node:test";
import assert from "node:assert/strict";
import { stageBacking, clientToStage, stageToClient } from "../stage-scale.js";
import { GAMEBOY, CANVAS } from "../../../draw/index.js";

test("3y7dmG: a vector stage is backed at its CSS size times devicePixelRatio, drawn through a frame-units scale", () => {
  const b = stageBacking({ size: { width: 1000, height: 560 }, css: { width: 500, height: 280 }, dpr: 2 });
  assert.deepEqual(b, { width: 1000, height: 560, scale: [1, 1], pixels: false });
  const small = stageBacking({ size: { width: 160, height: 144 }, css: { width: 640, height: 576 }, dpr: 2 });
  assert.deepEqual(small, { width: 1280, height: 1152, scale: [8, 8], pixels: false }, "a small frame is drawn sharp at the display's density");
  const odd = stageBacking({ size: { width: 300, height: 200 }, css: { width: 333.4, height: 222.2 }, dpr: 1.5 });
  assert.deepEqual([odd.width, odd.height], [500, 333], "whole device pixels");
  assert.deepEqual(odd.scale, [500 / 300, 333 / 200]);
});

test("3y7dmG: a profile that asks for whole pixels keeps one unit a pixel, and so does a stage not laid out yet", () => {
  assert.equal(GAMEBOY.pixels, true);
  assert.equal(CANVAS.pixels, undefined);
  assert.deepEqual(stageBacking({ size: { width: 160, height: 144 }, css: { width: 640, height: 576 }, dpr: 2, profile: GAMEBOY }), { width: 160, height: 144, scale: [1, 1], pixels: true });
  assert.deepEqual(stageBacking({ size: { width: 160, height: 144 }, css: { width: 640, height: 576 }, dpr: 2, profile: CANVAS }).pixels, false);
  assert.deepEqual(stageBacking({ size: { width: 160, height: 144 }, css: { width: 0, height: 0 }, dpr: 2 }), { width: 160, height: 144, scale: [1, 1], pixels: false }, "a hidden canvas has no CSS size");
  assert.deepEqual(stageBacking({ size: { width: 160, height: 144 }, css: { width: 320, height: 288 }, dpr: Number.NaN }).width, 320, "no devicePixelRatio reads as 1");
});

test("3y7dmG: a client point maps to stage units by the stage's size, and a stage point back, whatever the backing", () => {
  const rect = { left: 10, top: 20, width: 500, height: 280 };
  const size = { width: 1000, height: 560 };
  assert.deepEqual(clientToStage({ clientX: 260, clientY: 160 }, rect, size), [500, 280]);
  assert.deepEqual(stageToClient([500, 280], rect, size), [250, 140], "the offset inside the canvas's box, in CSS pixels");
  assert.deepEqual(clientToStage({ clientX: 10, clientY: 20 }, rect, size), [0, 0]);
  const p = [123.5, 77.25];
  const back = stageToClient(p, rect, size);
  assert.deepEqual(clientToStage({ clientX: rect.left + back[0], clientY: rect.top + back[1] }, rect, size), p, "round trip");
});
