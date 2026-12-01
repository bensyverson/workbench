// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// The Program's text is the source of truth, and the record in force follows it at once (reviewer-79, issues qgtpNs
// and vXxknp; the integrator's rulings of 2026-11-27 in project/2026-11-27-controls-draft.md, requirement 8): a
// release, an undo and an Apply are in force before the next frame, running or paused; a drag previews while paused;
// a Grip disabled for a moment leaves no lasting warning; a scrub, a seek or a rewind is a branch of the run, not of the
// text, so when the record in force is no longer the text's the session puts the text in force again at the new T.
// On the lens bench (examples/lens, no founding example), whose picture is a render view: a Grip is dragged as its view
// drags it (wb-grip, in the view's frame), an argument and a param are edited as a view edits them (wb-edit, wb-param),
// and the picture is the view's own render of the snapshot it is handed.
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset, reloadText } from "../../../core/load.js";
import { createSession } from "../session.js";
import { createEditor, rebuildWith } from "../../../core/editor.js";
import { createInputDevices, GESTURE_IDLE_MS } from "../input-devices.js";
import { frames } from "../../fixtures/bench.js";
import { plant } from "../fixtures/render-fixture.js";
import { lensPackage } from "./examples-fixture.js";
import { textFileOf } from "../../../core/text-file.js";
import { renderDiagnostics } from "../view-check.js";

// the bench view's own render function, by URL: a package's files are not type-checked (tsconfig.json), and a
// static import would pull this one in
const { render } = await import(new URL("../../../../examples/lens/lens-bench.js", import.meta.url).href);

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const LENS = lensPackage();

/** The lens bench as the page runs it, with an editor whose commits write back. */
async function lensBench(more = {}) {
  const loaded = await loadPreset({ packages: { lens: LENS }, package: "lens", example: "examples/bench.js" }, env);
  const f = frames();
  const said = [], remounts = [];
  const current = { loaded, session: null };
  let editor = null;
  current.session = createSession(loaded, {
    requestFrame: f.requestFrame, ...more,
    onCommit: (c) => { editor.write(c).then((r) => { if (!r.ok) said.push(...r.diagnostics); }); },
  });
  editor = createEditor({
    text: loaded.source,
    textFile: textFileOf(loaded),
    recordOf: (part) => current.session.recordOf(part),
    inForce: () => current.session.textInForce(),
    rebuild: rebuildWith({ reload: (t) => reloadText(current.loaded, t, env), current: () => current, remount: (next, why) => { remounts.push(why); current.loaded = next; } }),
  });
  current.session.start(); f.tick(0); f.tick(16);
  return { session: current.session, f, editor, said, remounts, rebuilds: () => current.session.page.run.log.inputs.filter((e) => e.kind === "rebuild") };
}
const settle = async () => { for (let i = 0; i < 5; i++) await new Promise((r) => setTimeout(r, 0)); };
/** The first lens's radius in a text. @param {string} t */
const radiusIn = (t) => Number(/radius: (\d+), at: \[30, 40\]/.exec(t)[1]);
const radiusInForce = (s) => s.recordOf("bench").lens[0].radius;
const disabledWarnings = (s) => s.page.status().page.filter((d) => /drawn disabled/.test(d.message)).map((d) => d.message);
/** The bench view's snapshot, and the picture its render makes of it. */
const shown = (s) => s.viewSnapshot("bench", "bench");
const picture = (s) => render(shown(s));
const allEnabled = (s) => shown(s).grips.every((g) => g.disabled === false);
/** Why a Grip is disabled (kit/page's diagnostic), or null: a view's snapshot says only that it is. */
const disabledOf = (s, grip, index) => s.page.grips().find((g) => g.part === "bench" && g.grip === grip && g.index === index).disabled;
/**
 * A drag as the bench's view sends it: a wb-grip preview where the pointer goes down (a point of the view's frame),
 * one for each move, and a commit at the release, at the last point.
 */
function grab(s, grip, index, x, y) {
  let at = [x, y];
  const send = (phase) => assert.deepEqual(s.viewEvent("bench", "wb-grip", { grip, index, at, phase }, "bench"), [], `${grip} [${index}] ${phase} at ${at}`);
  send("preview");
  return { move: (px, py) => { at = [px, py]; send("preview"); }, release: () => send("commit") };
}
/** A view's wb-edit or wb-param for the bench. */
const edit = (s, type, detail) => s.viewEvent("bench", type, detail, "bench");

test("a release is in force at once: before the next frame the record is the text's, every Grip is enabled and nothing is listed", async () => {
  const b = await lensBench();
  const s = b.session;
  const drag = grab(s, "radius", 0, 42, 40);
  drag.move(47, 40);
  b.f.tick(32);
  drag.release();
  await settle();
  assert.deepEqual(b.said, []);
  assert.equal(radiusIn(b.editor.text), 17);
  assert.equal(radiusInForce(s), 17, "the record in force is the new text's");
  assert.equal(s.textInForce(), true);
  assert.equal(allEnabled(s), true, JSON.stringify(shown(s).grips.map((g) => g.disabled)));
  assert.deepEqual(s.page.status().page.filter((d) => d.code === "H012"), []);
  assert.deepEqual(disabledWarnings(s), []);
});

test("paused: a drag previews at once, its release is in force at once, and an undo puts the previous text in force and redraws", async () => {
  const b = await lensBench();
  const s = b.session;
  s.pause();
  const before = picture(s);
  const T0 = s.page.run.seconds;
  const drag = grab(s, "radius", 0, 42, 40);
  drag.move(47, 40);
  b.f.tick(32);
  assert.equal(radiusInForce(s), 17, "the preview shows while paused");
  assert.notEqual(picture(s), before, "and the picture follows it");
  assert.match(picture(s), /<circle cx="30" cy="40" r="17"/, "the view draws the radius in force");
  drag.release();
  await settle();
  b.f.tick(48);
  assert.deepEqual(b.said, []);
  assert.equal(radiusIn(b.editor.text), 17);
  assert.equal(radiusInForce(s), 17);
  assert.equal(allEnabled(s), true);
  assert.equal(s.page.status().paused, true, "still paused");
  assert.ok(s.page.run.seconds - T0 <= 0.001 + 1e-9, "the run moved at most a millisecond");
  const r = await b.editor.undo();
  assert.equal(r.ok, true);
  assert.equal(radiusIn(b.editor.text), 12);
  assert.equal(radiusInForce(s), 12, "the undo is in force while paused");
  assert.equal(picture(s), before, "and the picture is the first one again");
  assert.equal(allEnabled(s), true);
});

test("a Grip disabled for a moment (the record in force not the text's) leaves no lasting warning once it is enabled again", async () => {
  const b = await lensBench();
  const s = b.session;
  const drag = grab(s, "radius", 0, 42, 40);
  drag.move(47, 40);
  b.f.tick(32);
  assert.equal(allEnabled(s), true, "a preview's record keeps the text's call: the other Grips stay enabled during a drag");
  drag.release();
  await settle();
  // the run's own rewind, past the session: the record of the text before, so the call's Grips are disabled (H012)
  s.page.run.rewind(0.02);
  assert.equal(disabledOf(s, "radius", 0)?.code, "H012");
  assert.equal(shown(s).grips.find((g) => g.id === "radius" && g.index === 0).disabled, true, "and the view is told so");
  assert.equal(disabledWarnings(s).length, 2, "said while they are: the rim and the center of the first lens");
  assert.equal((await b.editor.apply(b.editor.text)).ok, true);
  assert.equal(allEnabled(s), true);
  assert.deepEqual(disabledWarnings(s), [], "a disable that ended is not listed");
  // a lasting one still is: a computed argument
  const text = b.editor.text.replace("radius: 20, at: [65, 60]", "radius: 4 * 5, at: [65, 60]");
  assert.equal((await b.editor.apply(text)).ok, true);
  assert.equal(disabledOf(s, "radius", 1)?.code, "H011");
  assert.equal(disabledWarnings(s).length, 1, "the rim of the second lens (its center is a literal)");
});

test("a scrub back past a release puts the text in force again at the new T: the record agrees with the text and the Grips stay enabled", async () => {
  const b = await lensBench();
  const s = b.session;
  let T = 32;
  for (let i = 0; i < 6; i++) { b.f.tick(T); T += 16; }
  const drag = grab(s, "radius", 0, 42, 40);
  drag.move(47, 40);
  b.f.tick(T); T += 16;
  drag.release();
  await settle();
  for (let i = 0; i < 4; i++) { b.f.tick(T); T += 16; }
  // changed with the move onto a view (leaf daJRkn): this read `n - 2 + 1` with n the count before the scrub, which
  // held while a drag over the canvas logged two rebuilds; a view's wb-grip commit logs three (its commit moves, then
  // releases), all after the scrub's T, so the count is said outright
  assert.ok(b.rebuilds().length >= 2 && b.rebuilds().every((e) => e.record.lens[0].radius === 17), "the drag's rebuilds, each with the new radius");
  s.scrub(0.02);
  assert.equal(radiusIn(b.editor.text), 17, "the text is unchanged: a rewind is a branch of the run");
  assert.equal(radiusInForce(s), 17, "the text is in force again");
  assert.equal(b.rebuilds().length, 1, "the branch drops the drag's rebuilds, and logs one rebuild of the text");
  // the bench is a demand part, whose last instant was at 0, so the rebuild is stamped at the scrub's T itself
  assert.equal(b.rebuilds().at(-1).T, "1/50", "at the scrub's T");
  assert.equal(allEnabled(s), true);
  s.resume();
  for (let i = 0; i < 10; i++) { b.f.tick(T); T += 16; }
  assert.equal(radiusInForce(s), 17);
  assert.equal(allEnabled(s), true);
  // a scrub with the text in force logs nothing
  const m = b.rebuilds().length;
  s.scrub(0.1);
  assert.equal(b.rebuilds().length, m);
  assert.equal(radiusInForce(s), 17);
  // a seek forward on the branch agrees too
  s.seek(0.3);
  assert.equal(radiusInForce(s), 17);
  assert.equal(b.rebuilds().length, m);
});

test("Apply of the unchanged text rebuilds when the record in force is not the text's, and is a no-op when it is", async () => {
  const b = await lensBench();
  const s = b.session;
  const drag = grab(s, "radius", 0, 42, 40);
  drag.move(47, 40);
  b.f.tick(32);
  drag.release();
  await settle();
  b.f.tick(48);
  const n = b.rebuilds().length;
  const same = await b.editor.apply(b.editor.text);
  assert.deepEqual([same.ok, same.text, same.changed], [true, b.editor.text, false], "the text is in force: nothing to do");
  assert.equal(b.rebuilds().length, n);
  // a rewind made past the session (the run's own), to before the drag, leaves the record of the text before
  s.page.run.rewind(0.01);
  assert.equal(radiusInForce(s), 12);
  assert.equal(s.textInForce(), false);
  const r = await b.editor.apply(b.editor.text);
  assert.equal(r.ok, true);
  assert.equal(radiusInForce(s), 17, "the text is in force again");
  assert.equal(s.textInForce(), true);
  assert.equal(b.editor.canRedo, false);
});

test("two releases in one frame each write back: the second finds the first's record in force (the README's old limit)", async () => {
  const b = await lensBench();
  const s = b.session;
  const one = grab(s, "radius", 0, 42, 40);
  one.move(47, 40);
  b.f.tick(32);
  one.release();
  await settle();
  // no frame between: the second drag's only move is flushed by its release
  const two = grab(s, "radius", 1, 85, 60);
  two.move(88, 60);
  two.release();
  await settle();
  b.f.tick(48);
  assert.deepEqual(b.said, []);
  assert.match(b.editor.text, /radius: 17, at: \[30, 40\]/);
  assert.match(b.editor.text, /radius: 23, at: \[65, 60\]/);
  assert.equal(s.recordOf("bench").lens[1].radius, 23);
  assert.equal(s.textInForce(), true, "and still after the next frame: no preview of the drag lands after its write-back");
  assert.equal(allEnabled(s), true);
});

test("a MIDI knob on a part-local Control with to: its messages preview, and the gesture's end is one commit, one write-back and one undo step", async () => {
  const files = await plant(LENS, "lens.ui.js", (ui) => ui.replace('to: "param.focus", label: "Focus"', 'to: "param.focus", midi: { cc: 74 }, label: "Focus"'));
  const loaded = await loadPreset({ packages: { lens: files }, package: "lens", example: "examples/bench.js" }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error"), []);
  const f = frames(), poll = frames();
  const writes = [];
  const current = { loaded, session: null };
  let editor = null;
  current.session = createSession(loaded, { requestFrame: f.requestFrame, onCommit: (c) => writes.push(editor.write(c)) });
  editor = createEditor({ text: loaded.source, textFile: textFileOf(loaded), recordOf: (p) => current.session.recordOf(p), inForce: () => current.session.textInForce(), rebuild: rebuildWith({ reload: (t) => reloadText(current.loaded, t, env), current: () => current, remount: () => {} }) });
  const s = current.session;
  s.start(); f.tick(0); f.tick(16);
  if (s.page.locked) s.page.unlock();
  const d = createInputDevices({ forms: () => s.forms(), control: (n, r, e) => s.control(n, r, e), navigator: {}, requestFrame: poll.requestFrame, report: () => {}, locked: () => s.page.locked });
  let T = 32;
  for (const v of [70, 80, 90, 100, 110]) { d.message([0xb0, 74, v], T - 8); f.tick(T); poll.tick(T); T += 16; }
  assert.equal(writes.length, 0, "no write while the knob turns");
  assert.ok(s.page.run.params("bench").focus > 5, "the knob previews");
  poll.tick(T - 16 - 8 + GESTURE_IDLE_MS);
  assert.equal(writes.length, 1, "one commit when it rests");
  const r = await writes[0];
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.match(editor.text, /param\("focus", \{ value: 8\.66/);
  let undos = 0;
  while (editor.canUndo) { await editor.undo(); undos++; }
  assert.equal(undos, 1, "one undo step");
});

// issue APskkG L3 (reviewer-79): a view's preview that fails to build at the frame is listed under its kit code
test("a wb-edit preview that does not build is one H012 for the view, with its own code, not a LOAD problem", async () => {
  const staged = [], problems = [];
  const b = await lensBench({ onStage: (ds) => staged.push(...ds), onProblem: (m) => problems.push(m) });
  const s = b.session;
  assert.deepEqual(edit(s, "wb-edit", { to: "arg.bench.lens#1:0.radius", value: 400, phase: "preview" }), [], "a preview is checked when it is built");
  b.f.tick(32);
  b.f.tick(48);
  assert.deepEqual(problems, []);
  assert.deepEqual(staged.map((d) => [d.code, d.severity]), [["H012", "error"]], "said once, under its own code");
  assert.match(staged[0].message, /does not build/);
});

test("two releases on one call in one frame each write back (a lens's rim, then its center)", async () => {
  const b = await lensBench();
  const s = b.session;
  const rim = grab(s, "radius", 0, 42, 40);
  rim.move(47, 40);
  rim.release();
  await settle();
  const center = grab(s, "move", 0, 30, 40);
  center.move(35, 40);
  center.release();
  await settle();
  b.f.tick(32);
  assert.deepEqual(b.said, []);
  assert.match(b.editor.text, /\.lens\(\{ radius: 17, at: \[35, 40\] \}\)/);
  assert.equal(s.textInForce(), true);
  assert.equal(allEnabled(s), true);
});

// issue 7HuCx4: running too, so a commit logged after it (in force at once) is never overtaken by it at the next instant
test("a param edit (the params panel, a view's wb-param preview) is in force at once, running or paused", async () => {
  const b = await lensBench();
  const s = b.session;
  assert.deepEqual(s.setParam("bench", "focus", 6), []);
  assert.equal(s.page.run.params("bench").focus, 6, "running: at once");
  b.f.tick(32); b.f.tick(48);
  assert.equal(s.page.run.params("bench").focus, 6);
  s.pause();
  assert.deepEqual(s.setParam("bench", "focus", 7), []);
  assert.equal(s.page.run.params("bench").focus, 7, "paused: at once");
  assert.deepEqual(edit(s, "wb-param", { param: "focus", value: 8, phase: "preview" }), []);
  assert.equal(s.page.run.params("bench").focus, 8);
  assert.deepEqual(s.setParam("bench", "focus", 99).map((d) => d.code), ["N008"], "a refusal is still the run's");
  assert.equal(s.page.run.params("bench").focus, 8);
});

// issue 7HuCx4 (reviewer-82): the host's previews and commits of a target take effect in the order it logged them, so
// a preview logged before a commit never lands after it and overrides it
test("7HuCx4. a view's preview logged before its commit never lands after it: the commit is the last word", async () => {
  const b = await lensBench();
  const s = b.session;
  assert.deepEqual(edit(s, "wb-edit", { to: "arg.bench.lens#0:0.radius", value: 18, phase: "preview" }), []);
  b.f.tick(32); // the frame builds and logs the preview
  assert.deepEqual(edit(s, "wb-edit", { to: "arg.bench.lens#0:0.radius", value: 19 }), []);
  await settle();
  assert.equal(radiusInForce(s), 19, "the commit is in force at once");
  for (const t of [48, 64, 80, 96]) b.f.tick(t);
  assert.equal(radiusIn(b.editor.text), 19);
  assert.equal(radiusInForce(s), 19, "no preview logged before the commit lands after it");
  assert.equal(s.textInForce(), true);
  const stamps = b.rebuilds().map((e) => e.T);
  assert.deepEqual(stamps, [...stamps].sort((x, y) => { const v = (t) => { const [n, d = "1"] = String(t).split("/"); return Number(n) / Number(d); }; return v(x) - v(y); }), "and the log keeps them in the order they were logged");
});

// issue svaHXA N3 (reviewer-82): the text put in force again after a scrub can fail to rebuild there (its init throws),
// which leaves the record in force not the text's; each later scrub frame must not log the same failed rebuild again
test("svaHXA. a text whose rebuild fails after a scrub is tried once and said once, not on every scrub frame", async () => {
  const loaded = await loadPreset({ packages: { lens: LENS }, package: "lens", example: "examples/bench.js" }, env);
  const f = frames();
  const staged = [], problems = [];
  let broken = false, tries = 0;
  const own = loaded.rebuild;
  // the text's own build (no argument overridden) gives a lens with no center, whose init throws
  loaded.rebuild = (part, params, more) => { const r = own(part, params, more); if (!broken || Object.keys(more?.args ?? {}).length) return r; tries++; return { ...r, lens: [{ radius: 3 }] }; };
  const s = createSession(loaded, { requestFrame: f.requestFrame, onStage: (ds) => staged.push(...ds), onProblem: (m) => problems.push(m) });
  s.start(); f.tick(0); f.tick(16);
  assert.deepEqual(edit(s, "wb-edit", { to: "arg.bench.lens#0:0.radius", value: 18, phase: "preview" }), []);
  f.tick(32); f.tick(48);
  assert.equal(radiusInForce(s), 18, "the preview is in force, a record the text did not build");
  broken = true;
  const at = s.page.run.seconds;
  for (let i = 0; i < 6; i++) s.scrub(at - 0.001 * (i % 2)); // a scrub held near one place, frame after frame
  assert.equal(s.textInForce(), false, "the text's record failed to rebuild");
  assert.equal(tries, 1, "tried once, not on every scrub frame");
  assert.ok(s.page.run.builds.filter((b) => b.diagnostics?.length).length <= 1, "one failed rebuild at most in the log");
  const said = [...staged.map((d) => `${d.code} ${d.message}`), ...problems];
  assert.equal(said.length, 1, `said once: ${JSON.stringify(said)}`);
  assert.match(said[0], /bench/);
  // what must still work: another record in force (a new preview) is tried again, and puts the text in force when it builds
  broken = false;
  assert.deepEqual(edit(s, "wb-edit", { to: "arg.bench.lens#0:0.radius", value: 19, phase: "preview" }), []);
  f.tick(64);
  assert.equal(radiusInForce(s), 19);
  s.scrub(s.page.run.seconds);
  assert.equal(s.textInForce(), true, "a different record in force is tried again");
  assert.equal(radiusInForce(s), 12);
});

// The two tests of session-stage.test.js that are not about a canvas, kept here on a view (leaf daJRkn): that file
// went whole with the canvas stage (leaf E2Ro1W).

test("Apply of a text that changes the composition's parts reloads it as a new run, and says why", async () => {
  const b = await lensBench();
  const r = await b.editor.apply(b.editor.text.replace('lens("bench")', 'lens("bench2")'));
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal(b.remounts.length, 1);
  // the reason names what differs (issue 43varg: it was one fixed sentence, "parts or wires changed", whatever differed)
  assert.match(b.remounts[0], /changed in more than its parts' records \(its parts/);
  const bad = await b.editor.apply(b.editor.text.replace("radius: 12", "radius: 400"));
  assert.equal(bad.ok, false, "a radius past the Grammar's max does not build");
  assert.ok(bad.diagnostics.some((d) => d.severity === "error"));
});

test("yJU9zy. a second and a third Grip release from a view each write back: the run keeps the record of the text it was built from (kit/run, a same-key rebuild)", async () => {
  const b = await lensBench();
  const s = b.session;
  let T = 32;
  for (const [from, to, r] of [[42, 47, 17], [47, 50, 20], [50, 51, 21]]) {
    assert.deepEqual(shown(s).grips.find((g) => g.id === "radius" && g.index === 0).at, [from, 40], "the handle stands where the last release left it");
    const drag = grab(s, "radius", 0, from, 40);
    drag.move(to, 40);
    b.f.tick(T); T += 16;
    drag.release();
    await settle();
    b.f.tick(T); T += 16;
    assert.deepEqual(b.said, [], `release to ${r} wrote`);
    assert.match(b.editor.text, new RegExp(`radius: ${r}, at: \\[30, 40\\]`));
    assert.equal(s.recordOf("bench"), s.page.run.composed.parts.find((p) => p.name === "bench").record, "the session reads the run's record");
    assert.equal(disabledOf(s, "radius", 0), null, "the Grip stays enabled");
    assert.equal(allEnabled(s), true);
  }
});
