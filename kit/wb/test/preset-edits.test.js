// An argument edit and a build-time param sent to one play of an example run alone hold together, in either order, as
// the page holds them (whose text the edit is written into). The example is the lens bench's (examples/lens), its second
// lens placed by a build-time read of the focus slider.

import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset, replayBuild } from "../../core/load.js";
import { hashText, textOf, MANIFEST_PATH } from "../../package/index.js";
import { play } from "../index.js";
import { ENV } from "../../../scripts/wb/env.js";
import { readPackageDir } from "../../../scripts/pkg/dir.js";

const EXAMPLE = "examples/bench.js";

/** The lens bench with its example's text changed. @param {(text: string) => string} [change] */
async function bench(change = (t) => t.replace("at: [65, 60]", "at: [65, 10 * $.focus]")) {
  const files = readPackageDir(new URL("../../../examples/lens", import.meta.url).pathname);
  const text = change(String(textOf(files[EXAMPLE])));
  const manifest = JSON.parse(String(textOf(files[MANIFEST_PATH])));
  manifest.files[EXAMPLE] = await hashText(text);
  const loaded = await loadPreset({ packages: { lens: { ...files, [EXAMPLE]: text, [MANIFEST_PATH]: JSON.stringify(manifest) } }, package: "lens", example: EXAMPLE }, ENV);
  assert.ok(loaded.composed);
  return loaded;
}

const RADIUS = "bench.arg.bench.lens#0:0.radius=7";
const FOCUS = "bench.param.focus=3";

for (const [order, inputs] of [["the edit, then the param", [`0.1:${RADIUS}`, `0.2:${FOCUS}`]], ["the param, then the edit", [`0.1:${FOCUS}`, `0.2:${RADIUS}`]]]) {
  test(`${order}: the play holds both`, async () => {
    const r = await play({ target: "bench", roots: {}, loaded: await bench() }, { inputs: /** @type {string[]} */ (inputs), seconds: 0.5, state: ["bench"] }, ENV);
    assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error" && d.code !== "H011"), []);
    const { lenses } = /** @type {any} */ (r.read).state[0].state;
    assert.deepEqual([lenses[0].r, lenses[1].y], [7, 30]);
  });
}

test("a replay's build is handed the overrides a param rebuild keeps, as the live run's is", async () => {
  /** @type {unknown[]} */
  const asked = [];
  const loaded = /** @type {any} */ ({ rebuild: (/** @type {string} */ _p, /** @type {unknown} */ _v, /** @type {unknown} */ more) => { asked.push(more); return {}; } });
  const build = await replayBuild(loaded, { inputs: [] }, ENV);
  const more = { args: { "a.b:0": 1 }, from: { args: { "a.b:0": 1 }, at: { "a.b:0": "b:1:1" } } };
  build?.("a", {}, more);
  assert.deepEqual(asked, [more]);
});

test("an edit made after a param moved an earlier one's call: the play holds both on their own calls", async () => {
  const counted = () => `import { lens } from "../lens.grammar.js";

export default ($) => {
  let c = lens("bench").param("focus", { value: 5, min: 0, max: 10 });
  for (let i = 3; i < $.focus; i++) c = c.lens({ radius: 2, at: [1, 1] });
  return c.lens({ radius: 12, at: [30, 40] }).lens({ radius: 20, at: [65, 60] });
};
`;
  const inputs = ["0.1:bench.arg.bench.lens#2:0.radius=7", `0.2:bench.param.focus=4`, "0.3:bench.arg.bench.lens#2:0.radius=9"];
  const r = await play({ target: "bench", roots: {}, loaded: await bench(counted) }, { inputs, seconds: 0.5, state: ["bench"] }, ENV);
  assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error" && d.code !== "H011"), []);
  assert.deepEqual(/** @type {any} */ (r.read).state[0].state.lenses.map((/** @type {any} */ l) => l.r), [2, 7, 9]);
});
