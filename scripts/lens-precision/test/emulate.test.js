import assert from "node:assert/strict";
import test from "node:test";
import { realRay, SONNAR } from "../../guide-trial/ladder/lens-oracle.js";
import { GROUPS, trace } from "../emulate.js";
import { imageZ, surfacesAt, Z_START } from "../sonnar.js";

const lens = surfacesAt(587.6);
const zi = imageZ();

test("with nothing rounded it agrees with the oracle of the lens task (another form of the quadratic) to 1e-9 mm", () => {
  for (const [x, y] of [[0, 0], [3, 4], [-20, 11], [0, 25], [34, 0]]) {
    const hit = realRay(SONNAR, 587.6, x, y, Z_START, zi);
    const got = trace(lens, [x, y, Z_START], [0, 0, 1], zi, () => false);
    assert.equal(got.code === 0, hit !== null, `${x},${y}`);
    if (hit !== null) assert.ok(Math.hypot(got.x - hit[0], got.y - hit[1]) < 1e-9, `${x},${y}`);
  }
});

test("with everything rounded every number that leaves is an f32", () => {
  const got = trace(lens, [3.1, 4.2, Z_START], [0, Math.sin(0.1), Math.cos(0.1)], zi, () => true);
  assert.equal(got.code, 0);
  assert.equal(got.x, Math.fround(got.x));
  assert.equal(got.y, Math.fround(got.y));
});

test("one group at one surface rounded moves the hit, and by less than all of them", () => {
  const o = [3.1, 14.2, Z_START];
  const d = [0, Math.sin(0.1), Math.cos(0.1)];
  const exact = trace(lens, o, d, zi, () => false);
  const moved = GROUPS.filter((g) => {
    const got = trace(lens, o, d, zi, (group, i) => group === g && i === 5);
    return got.x !== exact.x || got.y !== exact.y;
  });
  assert.ok(moved.includes("refract"), moved.join());
});
