// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// The render check at load, and the generated fuzzer (leaf X7ckxu), on the render fixture (examples/render: pins and
// tag, neither a founding example). The fuzzer reads a loaded workbench's declarations alone (each Control's record
// and range, each Grip, each param), sends seeded interactions through the session a view's events go through, and
// asserts: nothing throws or traps, the state checks hold, a replay of the log reaches the same state, and every
// render view passes the render check on every snapshot. Its criterion is that it finds a planted fault.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, loadPreset } from "../../../core/load.js";
import { loadRenders, renderDiagnostics } from "../view-check.js";
import { fuzzWorkbench, runInteractions, formatFailure, interactionKinds } from "../view-fuzz.js";
import { plant, RENDER_FIXTURE } from "../fixtures/render-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const dir = (p) => fileURLToPath(new URL(`../../../../${RENDER_FIXTURE.dir}/${p}`, import.meta.url));
const PACKAGES = Object.fromEntries(RENDER_FIXTURE.packages.map((n) => [n, readPackageDir(dir(n))]));
const GLUE = { path: RENDER_FIXTURE.glue, text: readFileSync(dir(RENDER_FIXTURE.glue), "utf8") };
const load = async (packages = PACKAGES) => {
  const loaded = await loadWorkbench({ packages, glue: GLUE }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`), []);
  return loaded;
};

test("the fixture loads clean: three render views in a layout, each mounted in the kit's shell", async () => {
  const loaded = await load();
  const { renders, diagnostics } = await loadRenders(loaded, env.importUrl);
  assert.deepEqual(diagnostics, []);
  assert.deepEqual(Object.keys(renders), ["board.view.board", "board.view.panel", "plate.view.plate"]);
  assert.deepEqual(await renderDiagnostics(loaded, env.importUrl), []);
});

test("the render check runs when a workbench loads: a render that throws on its first snapshot is listed, with its view and a fix", async () => {
  const broken = await plant(PACKAGES.pins, "pins-panel.js", (t) => t.replace("const { state, params } = snapshot;", "const { state, params } = snapshot.nothing;"));
  const loaded = await loadWorkbench({ packages: { ...PACKAGES, pins: broken }, glue: GLUE }, env);
  const found = loaded.diagnostics.filter((d) => d.code.startsWith("W"));
  assert.deepEqual(found.map((d) => d.code), ["W001"]);
  assert.match(found[0].message, /board\.view\.panel's render threw at T = 0/);
  assert.equal(found[0].source, "package pins");
  assert.ok(loaded.composed, "the workbench still builds and runs: the view's place shows its part's text (H015)");
  // a module with no render export is W008; a preset is checked as a glue is
  const none = await plant(PACKAGES.pins, "pins-board.js", (t) => t.replace("export function render(", "export function draw("));
  const again = await loadPreset({ packages: { pins: none }, package: "pins", example: "examples/three.js" }, env);
  assert.deepEqual(again.diagnostics.filter((d) => /^[WU]/.test(d.code)).map((d) => d.code), ["W008"]);
  assert.match(again.diagnostics.find((d) => d.code === "W008").message, /board\.view\.board's render file \.\/pins-board\.js exports no render function/);
});

test("the fuzzer's interactions come from the declarations: every Control, param and Grip of every part", async () => {
  const loaded = await load();
  const kinds = interactionKinds(loaded);
  assert.deepEqual(kinds.fuzzed, ["board wb-control title (text)", "board wb-control gain (number)", "board wb-control on (toggle)", "board wb-control mode (choice)", "board wb-param tilt", "board wb-grip move", "board wb-grip lean"]);
  assert.deepEqual(kinds.skipped, []);
});

test("a short seeded run of the fixture passes, and the same seed sends the same interactions", async () => {
  const loaded = await load();
  const { renders } = await loadRenders(loaded, env.importUrl);
  const a = fuzzWorkbench(loaded, { seed: 1, steps: 60, renders });
  assert.equal(a.failure, null, a.failure ? formatFailure(a) : "");
  assert.equal(a.interactions.length, 60);
  assert.ok(a.interactions.some((i) => !i.valid) && a.interactions.some((i) => i.valid), "valid interactions and a share of invalid ones");
  assert.deepEqual(new Set(a.interactions.map((i) => i.type)), new Set(["wb-control", "wb-param", "wb-grip"]));
  assert.ok(a.checked.renders > 100 && a.checked.replays === 1, JSON.stringify(a.checked));
  const b = fuzzWorkbench(loaded, { seed: 1, steps: 60, renders });
  assert.deepEqual(b.interactions, a.interactions);
  assert.notDeepEqual(fuzzWorkbench(loaded, { seed: 2, steps: 60, renders }).interactions, a.interactions);
});

test("planted: a render that throws for one state is found, with the seed and the shortest prefix that reproduces it", async () => {
  const loaded = await load();
  const { renders } = await loadRenders(loaded, env.importUrl);
  const real = renders["board.view.panel"];
  const faulty = { ...renders, "board.view.panel": (s) => { if (s.state.mode === "hard") throw new Error("planted: hard"); return real(s); } };
  const r = fuzzWorkbench(loaded, { seed: 3, steps: 120, renders: faulty });
  assert.ok(r.failure, "the fault was not found");
  assert.equal(r.failure.code, "W001");
  assert.match(r.failure.message, /board\.view\.panel's render threw.*planted: hard/);
  assert.equal(r.failure.prefix.length, r.failure.at + 1);
  // the prefix alone reproduces it, and one interaction fewer does not
  assert.equal(runInteractions(loaded, r.failure.prefix, { renders: faulty }).failure?.code, "W001");
  assert.equal(runInteractions(loaded, r.failure.prefix.slice(0, -1), { renders: faulty }).failure, null);
  const text = formatFailure(r);
  assert.match(text, /seed 3/);
  assert.match(text, new RegExp(`shortest prefix that reproduces it \\(${r.failure.prefix.length} interactions?\\)`));
});

test("planted: a step that throws at a range's edge is found, as the run's own diagnostic", async () => {
  const broken = await plant(PACKAGES.pins, "pins.runtime.js", (t) => t.replace("step: (s, { inputs }) => ({", 'step: (s, { inputs }) => (last(inputs.gain, s.gain) === 1 ? (() => { throw new Error("planted: gain at its max"); })() : {'));
  const loaded = await load({ ...PACKAGES, pins: broken });
  const { renders } = await loadRenders(loaded, env.importUrl);
  const r = fuzzWorkbench(loaded, { seed: 5, steps: 200, renders });
  assert.ok(r.failure, "the fault was not found");
  assert.equal(r.failure.code, "N004");
  assert.match(r.failure.message, /planted: gain at its max/);
  assert.deepEqual(r.failure.prefix.at(-1).detail.value, { value: 1 }, "the interaction that tripped it sent the range's edge");
});

test("planted: a render that does not escape text is found by a title with markup in it", async () => {
  const loaded = await load();
  const { renders } = await loadRenders(loaded, env.importUrl);
  const faulty = { ...renders, "board.view.panel": (s) => `<p>${s.state.title}</p>` };
  const r = fuzzWorkbench(loaded, { seed: 1, steps: 200, renders: faulty });
  assert.equal(r.failure?.code, "W003", r.failure ? formatFailure(r) : "not found");
});
