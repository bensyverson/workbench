// An argument edit and a build-time param sent to one play of an example run alone hold together, in either order, as
// the page holds them (whose text the edit is written into). The example is the lens bench's (examples/lens), its second
// lens placed by a build-time read of the focus slider.

import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset, replayBuild } from "../../core/load.js";
import { hashText, textOf, MANIFEST_PATH } from "../../package/index.js";
import { play } from "../index.js";
import { judgeInputs } from "../inputs.js";
import { createSession } from "../../page/host/session.js";
import { writeBack } from "../../page/writeback.js";
import { textFileOf } from "../../core/text-file.js";
import { reloadText } from "../../core/load.js";
import { createRun, replay } from "../../run/index.js";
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

/** @typedef {{ param: number } | { arg: string, value: number }} Step  a focus set, or an argument edited */

/** The lens bench whose example builds its lenses with `body`, after the focus slider. @param {string} body */
const focused = (body) => bench(() => `import { lens } from "../lens.grammar.js";

export default ($) => {
  let c = lens("bench").param("focus", { value: 5, min: 0, max: 10 });
${body}
};
`);

/** @param {any} state */
const radii = (state) => state.lenses.map((/** @type {any} */ l) => l.r);

/** The page's own way: each argument edit written into the text and installed, each param sent. @param {any} loaded @param {Step[]} steps */
async function onPage(loaded, steps) {
  const session = createSession(loaded, { requestFrame: () => {}, run: { seed: 0 } });
  let now = loaded;
  for (const s of steps) {
    if ("param" in s) assert.deepEqual(session.setParam("bench", "focus", s.param), []);
    else {
      const w = writeBack(now.source, session.recordOf("bench"), `arg.${s.arg}`, s.value, textFileOf(now));
      assert.ok(w.ok, JSON.stringify(w));
      now = await reloadText(now, w.text, { ...ENV, renderCheck: async () => [] });
      assert.deepEqual(session.install(now), { ok: true });
    }
  }
  session.page.run.runUntil(session.page.run.seconds + 0.5);
  const held = radii(session.page.run.state("bench"));
  session.stop();
  return held;
}

/** @param {Step[]} steps */
const flags = (steps) => steps.map((s, i) => `${(i + 1) / 10}:${"param" in s ? `bench.param.focus=${s.param}` : `bench.arg.${s.arg}=${s.value}`}`);

/** @param {any} loaded @param {Step[]} steps */
async function onWb(loaded, steps) {
  const r = await play({ target: "bench", roots: {}, loaded }, { inputs: flags(steps), seconds: 1, state: ["bench"] }, ENV);
  assert.deepEqual(r.diagnostics.filter((d) => d.code !== "H011"), []);
  return radii(/** @type {any} */ (r.read).state[0].state);
}

const REMOVABLE = `  if ($.focus < 8) c = c.lens({ radius: 12, at: [30, 40] });
  return c.lens({ radius: 20, at: [65, 60] });`;

/** @type {Array<[string, string, Step[], number[]]>} each: a name, the example's body, what is sent and the lenses' radii after */
const ALIKE = [
  ["an edit stays through a param that takes its call away and brings it back", REMOVABLE,
    [{ arg: "bench.lens#0:0.radius", value: 7 }, { param: 9 }, { param: 5 }], [7, 20]],
  ["an edit made after that does not meet the first one dropped", `  c = c.lens({ radius: 20, at: [65, 60] });
  if ($.focus < 8) c = c.lens({ radius: 12, at: [30, 40] });
  return c;`,
    [{ arg: "bench.lens#1:0.radius", value: 7 }, { param: 9 }, { arg: "bench.lens#0:0.radius", value: 9 }, { param: 5 }], [9, 7]],
  ["an edit of a loop that ran once holds on every call when the loop grows", `  for (let i = 4; i < $.focus; i++) c = c.lens({ radius: 12, at: [30, 40] });
  return c;`,
    [{ arg: "bench.lens#0:0.radius", value: 7 }, { param: 7 }], [7, 7, 7]],
  ["an edit through a param read by name writes the param's declared value", `  return c.lens({ radius: $.focus, at: [30, 40] });`,
    [{ param: 6 }, { arg: "bench.lens#0:0.radius", value: 8 }, { param: 9 }], [9]],
];

for (const [name, body, steps, expected] of ALIKE) {
  test(`${name}, in a play as on the page`, async () => {
    assert.deepEqual(await onPage(await focused(body), steps), expected);
    assert.deepEqual(await onWb(await focused(body), steps), expected);
  });
}

test("a play's log written to text replays on a load of its own, building from the texts it carries", async () => {
  const steps = /** @type {Step[]} */ ([{ arg: "bench.lens#0:0.radius", value: 7 }, { param: 9 }, { param: 5 }]);
  const loaded = await focused(REMOVABLE);
  const sent = /** @type {any} */ (await judgeInputs(flags(steps), loaded, 0, ENV, () => false));
  const edits = sent.entries.filter((/** @type {any} */ e) => e.kind === "rebuild");
  assert.equal(edits.length, 1);
  assert.match(edits[0].text, /radius: 7/);
  assert.equal(edits[0].overrides, undefined);
  const options = (/** @type {any} */ l) => ({ runtimes: l.runtimes, packages: l.packages.map((/** @type {any} */ p) => p.loaded) });
  const run = createRun(loaded.composed, { ...options(loaded), build: /** @type {any} */ (await replayBuild(loaded, { inputs: sent.entries }, ENV)), inputs: sent.entries });
  run.runUntil(1);
  const record = JSON.parse(JSON.stringify(run.record()));
  const other = await focused(REMOVABLE);
  const again = replay(/** @type {any} */ (other.composed), { ...options(other), build: /** @type {any} */ (await replayBuild(other, record.log, ENV)) }, record);
  assert.equal(again.ok, true, JSON.stringify(again.diagnostics));
  assert.deepEqual(radii(again.run.state("bench")), [7, 20]);
});

test("a session handed a log and its build still takes an edit of its own, and a param after it builds from that text", async () => {
  const loaded = await focused(REMOVABLE);
  const sent = /** @type {any} */ (await judgeInputs(flags([{ arg: "bench.lens#0:0.radius", value: 7 }]), loaded, 0, ENV, () => false));
  const build = /** @type {any} */ (await replayBuild(loaded, { inputs: sent.entries }, ENV));
  const session = createSession(loaded, { requestFrame: () => {}, run: { seed: 0, inputs: sent.entries, build } });
  session.page.run.runUntil(0.5);
  const logged = sent.entries.find((/** @type {any} */ e) => e.kind === "rebuild").text;
  const w = writeBack(logged, session.recordOf("bench"), "arg.bench.lens#1:0.radius", 11, textFileOf(loaded));
  assert.ok(w.ok, JSON.stringify(w));
  assert.deepEqual(session.install(await reloadText(loaded, w.text, { ...ENV, renderCheck: async () => [] })), { ok: true });
  assert.deepEqual(session.setParam("bench", "focus", 6), []);
  session.page.run.runUntil(1);
  assert.deepEqual(radii(session.page.run.state("bench")), [7, 11]);
  session.stop();
});
