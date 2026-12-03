// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// The examples a newcomer opens first, held to what the page holds them to (leaf daJRkn): each loads clean, every
// render view passes the render check at load and a seeded run of the generated fuzzer, and each does its one thing.
// The lens bench (examples/lens) is one package shown alone: a Grip's release from its view writes the literal back
// into the Program's text. The survey (examples/survey) is three packages whose views are one stack, driven with keys
// through a declared Control. Neither is a founding example, and neither declares a stage.
import { test } from "node:test";
import assert from "node:assert/strict";
import { reloadText } from "../../../core/load.js";
import { createEditor, rebuildWith } from "../../../core/editor.js";
import { loadRenders, renderDiagnostics } from "../view-check.js";
import { fuzzWorkbench, formatFailure, interactionKinds } from "../view-fuzz.js";
import { placedViews } from "../view-feed.js";
import { env, survey, surveyPackages, lensPackage, preset, mount, play, errors } from "./examples-fixture.js";
import { textFileOf } from "../../../core/text-file.js";

/** What a package's Dialect and UI declare of the older picture path: an input shaped like the kit's old pointer record, a stage. */
const olderPath = (p) => {
  const seams = p.loaded.dialect.seams ?? {};
  const ports = [...Object.values(seams.in ?? {}), ...Object.values(seams.out ?? {})];
  return {
    pointer: ports.filter((o) => /phase/.test(JSON.stringify(o.seam ?? {})) && /wheel/.test(JSON.stringify(o.seam ?? {}))).map((o) => o.name),
    stage: p.loaded.ui?.stage ?? null,
  };
};
const fuzzed = async (loaded, seed, steps) => {
  const { renders, diagnostics } = await loadRenders(loaded, env.importUrl);
  assert.deepEqual(diagnostics, []);
  const r = fuzzWorkbench(loaded, { seed, steps, renders });
  assert.equal(r.failure, null, r.failure ? formatFailure(r) : "");
  return r;
};

test("examples/lens declares no pointer-record input and no stage; it loads clean with its bench a framed render view, and the render check is clean", async () => {
  const text = Object.entries(lensPackage()).filter(([p]) => p.endsWith(".js")).map(([, t]) => String(t)).join("\n");
  assert.doesNotMatch(text, /\bstage\b|\btiles\b/);
  const w = await preset("lens", "examples/bench.js");
  assert.deepEqual(w.diagnostics, []);
  assert.deepEqual(olderPath(w.packages[0]), { pointer: [], stage: null });
  const { s, f } = mount(w);
  s.start(); f.tick(0); f.tick(16);
  assert.deepEqual(placedViews(s.layout).map((v) => `${v.part}.${v.view}`), ["bench.bench"]);
  const snap = s.viewSnapshot("bench", "bench");
  assert.deepEqual(snap.frame, { name: "u", extent: { min: [0, 0], max: [100, 100] } });
  assert.deepEqual(snap.grips.map((g) => [g.id, g.index, g.at, g.disabled]), [["radius", 0, [42, 40], false], ["radius", 1, [85, 60], false], ["move", 0, [30, 40], false], ["move", 1, [65, 60], false]]);
  assert.deepEqual(Object.keys((await loadRenders(w, env.importUrl)).renders), ["bench.view.bench"]);
  assert.deepEqual(await renderDiagnostics(w, env.importUrl), []);
  s.stop();
});

test("examples/lens: a Grip's release from the view writes the literal back into the Program's text, one undo step (a rim's radius, then a center's position)", async () => {
  const loaded = await preset("lens", "examples/bench.js");
  const current = { loaded, session: null };
  let editor = null;
  const said = [];
  const m = mount(loaded, { onCommit: (c) => { editor.write(c).then((r) => { if (!r.ok) said.push(...r.diagnostics); }); } });
  current.session = m.s;
  editor = createEditor({
    text: loaded.source, textFile: textFileOf(loaded), recordOf: (part) => m.s.recordOf(part), inForce: () => m.s.textInForce(),
    rebuild: rebuildWith({ reload: (t) => reloadText(current.loaded, t, env), current: () => current, remount: (next) => { current.loaded = next; } }),
  });
  const settle = async () => { for (let i = 0; i < 5; i++) await new Promise((r) => setTimeout(r, 0)); };
  m.s.start(); m.f.tick(0); m.f.tick(16);
  const grip = (detail) => m.s.viewEvent("bench", "wb-grip", detail, "bench");
  // the rim of the first lens, taken at its handle and let go five units to the right
  assert.deepEqual(grip({ grip: "radius", index: 0, at: [42, 40], phase: "preview" }), []);
  assert.deepEqual(grip({ grip: "radius", index: 0, at: [47, 41], phase: "preview" }), []);
  m.f.tick(32);
  assert.equal(m.s.viewSnapshot("bench", "bench").state.lenses[0].r, 17, "the preview shows in the view's snapshot");
  assert.match(editor.text, /radius: 12, at: \[30, 40\]/, "a preview writes nothing");
  assert.deepEqual(grip({ grip: "radius", index: 0, at: [47, 41], phase: "commit" }), []);
  await settle();
  assert.deepEqual(said, []);
  assert.match(editor.text, /\.lens\(\{ radius: 17, at: \[30, 40\] \}\)/, "the release wrote the radius");
  assert.equal(m.s.textInForce(), true);
  // its center: a commit alone is a whole drag from the Grip's own point
  assert.deepEqual(grip({ grip: "move", index: 0, at: [35, 44] }), []);
  await settle();
  assert.deepEqual(said, []);
  assert.match(editor.text, /\.lens\(\{ radius: 17, at: \[35, 44\] \}\)/, "and the position");
  assert.equal((await editor.undo()).ok, true);
  assert.match(editor.text, /\.lens\(\{ radius: 17, at: \[30, 40\] \}\)/, "one undo step a release");
  m.s.stop();
});

test("examples/lens: a seeded run of the generated fuzzer is clean, and it drags both Grips and plays the bench's own Control", async () => {
  const loaded = await preset("lens", "examples/bench.js");
  const kinds = interactionKinds(loaded);
  assert.deepEqual([kinds.fuzzed, kinds.skipped], [["bench wb-control focus (number)", "bench wb-param focus", "bench wb-grip radius", "bench wb-grip move"], []]);
  const r = await fuzzed(loaded, 7, 80);
  assert.equal(r.interactions.length, 80);
  assert.ok(r.checked.renders > 80 && r.checked.replays === 1, JSON.stringify(r.checked));
});

test("examples/survey: three packages' views are one stack, none on the older picture path; it loads clean and the render check is clean", async () => {
  const text = Object.values(surveyPackages()).flatMap((files) => Object.entries(files).filter(([p]) => p.endsWith(".js")).map(([, t]) => String(t))).join("\n");
  assert.doesNotMatch(text, /\bstage\b|\btiles\b/);
  const w = await survey();
  assert.deepEqual(w.diagnostics, []);
  // the diagnostics tool is no Dialect, so it has no ports and no stage
  for (const p of w.packages.filter((q) => !q.loaded.tool)) assert.deepEqual(olderPath(p), { pointer: [], stage: null }, p.name);
  const { s, f } = mount(w);
  s.start(); f.tick(0); f.tick(16);
  const stack = s.layout.items[0];
  assert.equal(stack.kind, "stack");
  assert.deepEqual(stack.items.map((v) => `${v.part}.${v.view}`), ["ground.ground", "scout.rover", "log.plate"], "one view of each package, the ground at the bottom");
  assert.deepEqual(new Set(stack.items.map((v) => w.composed.parts.find((p) => p.name === v.part).dialect)), new Set(["site", "rover", "tally"]));
  const plan = s.stack(stack);
  assert.equal(plan.ok, true, JSON.stringify(plan));
  assert.deepEqual(Object.keys((await loadRenders(w, env.importUrl)).renders), ["ground.view.ground", "scout.view.rover", "log.view.plate"]);
  assert.deepEqual(await renderDiagnostics(w, env.importUrl), []);
  s.stop();
});

test("examples/survey is played with keys through a declared Control: a held key drives the rover, a sample it reaches is taken, and the tally counts it over a wire", async () => {
  const w = await survey();
  const { s, f } = mount(w);
  s.start(); f.tick(0); f.tick(16);
  assert.equal(s.page.locked, true, "a page whose Controls take keys starts locked: Click to start");
  s.page.unlock();
  const at0 = s.viewSnapshot("scout", "rover").state;
  assert.equal(s.key({ type: "keydown", code: "KeyP" }), false, "a key no Control declares is not the page's");
  assert.equal(s.key({ type: "keydown", code: "ArrowRight" }), true, "the arrow is the drive Control's");
  play(f, 1000, 32);
  const sent = s.page.run.log.inputs.filter((e) => e.kind === "control");
  assert.deepEqual([sent[0].part, sent[0].name, sent[0].value], ["page", "scout.drive", { up: false, down: false, left: false, right: true }]);
  const at1 = s.viewSnapshot("scout", "rover").state;
  assert.ok(at1.x > at0.x + 20 && at1.y === at0.y, `the rover went east: ${at0.x} to ${at1.x}`);
  assert.equal(s.key({ type: "keyup", code: "ArrowRight" }), true);
  play(f, 1200, 1016);
  const rest = s.viewSnapshot("scout", "rover").state.x;
  play(f, 1500, 1216);
  assert.equal(s.viewSnapshot("scout", "rover").state.x, rest, "released, it stands");
  // the first sample lies due east of the start, so the drive passed over it
  const ground = s.viewSnapshot("ground", "ground");
  assert.equal(ground.state.samples.filter((x) => x.taken).length, 1);
  assert.equal(ground.reads.left, ground.state.samples.length - 1);
  const plate = s.viewSnapshot("log", "plate").state;
  assert.deepEqual([plate.found, plate.points, plate.left], [1, ground.state.samples.find((x) => x.taken).worth, ground.state.samples.length - 1]);
  s.stop();
});

test("examples/survey: a seeded run of the generated fuzzer is clean on the glue, and it plays the drive Control and both params", async () => {
  const loaded = await survey();
  const kinds = interactionKinds(loaded);
  assert.deepEqual([kinds.fuzzed, kinds.skipped], [["ground wb-param reach", "scout wb-control drive (buttons)", "scout wb-param speed"], []]);
  const r = await fuzzed(loaded, 11, 80);
  assert.equal(r.interactions.length, 80);
  assert.ok(r.interactions.some((i) => i.type === "wb-control" && i.valid), "it drove the rover");
  assert.ok(r.checked.renders > 200 && r.checked.replays === 1, JSON.stringify(r.checked));
});

test("examples/survey: each package's own example loads alone as a preset, and its render check is clean", async () => {
  for (const [name, example] of [["site", "examples/scatter.js"], ["site", "examples/grid.js"], ["rover", "examples/scout.js"], ["tally", "examples/log.js"]]) {
    const w = await preset(name, example);
    assert.deepEqual(errors(w), [], `${name}/${example}`);
    assert.deepEqual(w.diagnostics, [], `${name}/${example}`);
  }
});
