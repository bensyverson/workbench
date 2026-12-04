// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// The timeline holds the Program (project/2026-12-02-timeline-holds-the-program-design.md, stage 1): "At any moment
// on the timeline, the page shows what was true then: Program text, params, inputs and run state." The invariants,
// quoted from the brief:
//   "a run is a pure function of the composed record, its params and its input log"
//   "scrubbing and then Resume yields the same state, text and values as never having scrubbed"
//   "a scrub logs nothing new and discards nothing"
//   "the editor's text at T always builds the records in force at T (a Grip must never write into a text that is not
//   the one shown)"
//   "an edit that fails to apply leaves run, log, later history and text as they were"
// Through a Core over the page's own sessions, as the page runs them, on the lens bench (a tick part), the gallery's
// Grotesk (where it was reported: job VBVcUa; the gallery's Grotesk declares clock "none" since 2026-12-04, so the
// scrub tests read it on a display clock), its Lens Bench with no clock (which has no timeline), and the survey. None
// is a founding one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createCore } from "../core.js";
import { reloadText, replayBuild } from "../load.js";
import { createSession } from "../../page/host/session.js";
import { frames } from "../../page/fixtures/bench.js";
import { replay } from "../../run/index.js";
import { qText } from "../../define/rational.js";
import { env, lensPackage, ROOT } from "../../page/host/test/examples-fixture.js";
import { readPackageDir } from "../../../scripts/pkg/dir.js";
import { opened as survey, fused, settle, UNWIRED, GOOD, MOVED } from "./core-fixture.js";

/** A Core whose frames are ticked by hand, its open workbench unlocked: `play(n)` gives n display frames. */
function desk(loading = env) {
  const f = frames();
  const core = createCore({ env: loading, requestFrame: f.requestFrame, createSession });
  let ms = 0;
  const play = (n = 10) => { for (let i = 0; i < n; i++) f.tick(ms += 16); };
  return { core, play };
}
/** Waits for a write the Core was asked for (a release's, which it does not hand back) to move the text. */
async function written(d, act) {
  const was = d.core.text;
  act();
  for (let i = 0; i < 1000 && d.core.text === was; i++) await new Promise((r) => setTimeout(r, 2));
  assert.notEqual(d.core.text, was, JSON.stringify(d.core.diagnostics().map((x) => x.text)));
}
const run = (d) => d.core.run.page.run;
/** The run's record and where its later history reaches: what "a scrub logs nothing new and discards nothing" compares. */
const whole = (d) => ({ record: JSON.parse(JSON.stringify(run(d).record())), later: run(d).later });
/** What the page shows of one part at this moment. */
function shown(d, part) {
  const s = d.core.run;
  return {
    text: d.core.text, source: d.core.loaded.source, read: s.texts[part], params: { ...run(d).params(part) },
    state: run(d).state(part), record: s.recordOf(part), canUndo: d.core.canUndo, canRedo: d.core.canRedo,
  };
}
const same = (got, want, said) => { for (const k of Object.keys(want)) assert.deepEqual(got[k], want[k], `${said}: ${k}`); };
/** Pauses, notes what is shown with its T, and plays on past it, so that what comes next is stamped later. */
function moment(d, part) {
  d.core.run.pause();
  const m = { T: run(d).seconds, was: shown(d, part) };
  d.core.run.resume();
  d.play(2);
  return m;
}
/** The run's log replays from the load it began on, its texts built again for the build-time params after them. */
async function replays(d, initial, loading = env) {
  const record = JSON.parse(JSON.stringify(run(d).record()));
  const build = await replayBuild(initial, record.log, loading);
  const r = replay(initial.composed, { runtimes: initial.runtimes, packages: initial.packages.map((p) => p.loaded), ...(build ? { build } : {}) }, record);
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
}

// ---- the lens bench: a tick run ----

async function lens() {
  const d = desk();
  d.core.add({ packages: { lens: lensPackage() } });
  await d.core.openPreset("lens", "examples/bench.js");
  d.play(2);
  return { ...d, initial: d.core.loaded };
}
const radius = (d) => d.core.run.recordOf("bench").lens[0].radius;
const grip = (d, at, phase) => assert.deepEqual(d.core.run.viewEvent("bench", "wb-grip", { grip: "radius", index: 0, at, phase }, "bench"), []);
/** The first lens's radius dragged out by 5, released and written back. */
async function widen(d) {
  grip(d, [42, 40], "preview");
  grip(d, [47, 40], "preview");
  d.play(2);
  await written(d, () => grip(d, [47, 40], "commit"));
}
const moveSecond = (t) => t.replace("at: [65, 60]", "at: [70, 55]");

/** Plays, releases a Grip, sets a param, applies an edit, undoes it, and plays on; notes the moment after each. */
async function played() {
  const d = await lens();
  d.play();
  const start = moment(d, "bench");
  await widen(d);
  d.play();
  const released = moment(d, "bench");
  assert.deepEqual(d.core.run.setParam("bench", "focus", 8), []);
  d.play();
  const set = moment(d, "bench");
  assert.equal((await d.core.apply(moveSecond(d.core.text))).ok, true);
  d.play();
  const applied = moment(d, "bench");
  assert.equal((await d.core.undo()).ok, true);
  d.play();
  const undone = moment(d, "bench");
  return { d, start, released, set, applied, undone, all: [start, released, set, applied, undone] };
}

test("scrubbing shows the text, params, records and undo steps of each moment, and logs nothing new and discards nothing", async () => {
  const { d, all, start, released, applied, undone } = await played();
  assert.deepEqual([start.was.canUndo, released.was.canUndo, applied.was.canRedo, undone.was.canRedo], [false, true, false, true]);
  assert.notEqual(released.was.text, start.was.text);
  assert.notEqual(applied.was.text, released.was.text);
  assert.equal(undone.was.text, released.was.text);
  d.core.run.pause();
  const head = d.core.run.snapshot().head;
  const before = whole(d);
  for (const i of [0, 3, 1, 4, 2, 0, 4, 1]) {
    d.core.run.scrub(all[i].T);
    same(shown(d, "bench"), all[i].was, `moment ${i}`);
    assert.equal(d.core.run.snapshot().head, head);
    await replays(d, d.initial);
  }
  d.core.run.scrub(head);
  assert.deepEqual(whole(d), before);
});

test("scrubbing back and then Resume yields the same state, text and values as never having scrubbed", async () => {
  const { d, start, undone } = await played();
  d.core.run.pause();
  const head = d.core.run.snapshot().head;
  const was = { shown: shown(d, "bench"), whole: whole(d) };
  d.core.run.scrub(start.T / 2);
  d.core.run.resume();
  const texts = [];
  const off = d.core.subscribe((c) => { if (c === "text") texts.push(d.core.text); });
  for (let i = 0; i < 500 && run(d).later; i++) d.play(1);
  off();
  assert.equal(run(d).later, null);
  assert.deepEqual([...new Set(texts)].length, 2, "Resume played the text edits again, each told as it played");
  same(shown(d, "bench"), was.shown, "after Resume");
  assert.deepEqual(whole(d).record.log.inputs.filter((e) => e.kind !== "frame"), was.whole.record.log.inputs.filter((e) => e.kind !== "frame"));
  assert.deepEqual(whole(d).record.hashes.slice(0, was.whole.record.hashes.length), was.whole.record.hashes);
  assert.ok(run(d).seconds >= head);
  assert.equal(d.core.text, undone.was.text);
  await replays(d, d.initial);
});

test("an edit made from an earlier point discards the later history, text edits included: an Apply", async () => {
  const { d, released } = await played();
  d.core.run.scrub(released.T);
  const edited = d.core.text.replace("radius: 20", "radius: 22");
  assert.equal((await d.core.apply(edited)).ok, true);
  assert.equal(run(d).later, null);
  assert.deepEqual([d.core.text, d.core.canUndo, d.core.canRedo], [edited, true, false]);
  assert.ok(d.core.run.snapshot().head <= released.T + 0.002);
  assert.deepEqual(run(d).log.inputs.filter((e) => e.kind === "param"), []);
  assert.equal((await d.core.undo()).ok, true);
  assert.equal(d.core.text, released.was.text);
  await replays(d, d.initial);
});

test("an undo is an edit made at the moment shown: it undoes that moment's last text edit and discards the later history", async () => {
  const { d, start, released } = await played();
  d.core.run.scrub(released.T);
  assert.equal((await d.core.undo()).ok, true);
  assert.equal(d.core.text, start.was.text);
  assert.equal(radius(d), 12);
  assert.deepEqual([run(d).later, d.core.canUndo, d.core.canRedo], [null, false, true]);
  assert.equal((await d.core.redo()).ok, true);
  assert.equal(d.core.text, released.was.text);
  // before every edit there is nothing to undo
  d.core.run.scrub(start.T / 2);
  assert.deepEqual([d.core.canUndo, d.core.canRedo], [false, false]);
  assert.equal((await d.core.undo()).changed, false);
  assert.ok(run(d).later);
});

test("an Apply that does not build, and one of the text shown, leave run, log, later history and text as they were", async () => {
  const { d, released } = await played();
  d.core.run.scrub(released.T);
  const was = { shown: shown(d, "bench"), whole: whole(d) };
  assert.equal((await d.core.apply(`${d.core.text}\nthis is not JavaScript (`)).ok, false);
  assert.equal((await d.core.apply(d.core.text)).changed, false);
  same(shown(d, "bench"), was.shown, "refused");
  assert.deepEqual(whole(d), was.whole);
});

test("an edit the run cannot rebuild by and no new run can start leaves run, log, later history and text as they were", async (t) => {
  const f = await fused();
  t.after(() => delete globalThis.roverFuse);
  globalThis.roverFuse = 25;
  const b = await survey(f.glue.text, {});
  b.core.add(f);
  await b.core.open();
  b.core.run.page.run.runUntil(1);
  b.core.run.scrub(0.5);
  const was = { run: b.core.run, text: b.core.text, whole: { record: JSON.parse(JSON.stringify(b.core.run.page.run.record())), later: b.core.run.page.run.later } };
  assert.equal((await b.core.apply(MOVED)).ok, false);
  assert.equal(b.core.run, was.run);
  assert.equal(b.core.text, was.text);
  assert.deepEqual({ record: JSON.parse(JSON.stringify(b.core.run.page.run.record())), later: b.core.run.page.run.later }, was.whole);
});

test("a structural edit ends the timeline and starts a new one, and the page says so", async () => {
  const b = await survey();
  b.core.run.page.run.runUntil(1);
  b.core.run.scrub(0.5);
  const first = b.core.run;
  assert.equal((await b.core.apply(UNWIRED)).ok, true);
  assert.notEqual(b.core.run, first);
  assert.deepEqual([b.core.run.page.run.seconds, b.core.run.page.run.later, b.core.text], [0, null, UNWIRED]);
  assert.match(b.listed("editor").at(-1).message, /the timeline restarted/);
  // the undo steps come across, and going back across the change restarts the timeline again
  assert.equal(b.core.canUndo, true);
  assert.equal((await b.core.undo()).ok, true);
  assert.equal(b.core.text, GOOD);
  assert.equal(b.listed("editor").filter((x) => /the timeline restarted/.test(x.message)).length, 2);
  await settle();
});

test("in a new timeline, a scrub follows its own text edits back to the text it began on", async () => {
  const b = await survey();
  assert.equal((await b.core.apply(UNWIRED)).ok, true);
  const s = b.core.run;
  s.page.run.runUntil(0.5);
  const edited = UNWIRED.replace('"reach", { value: 6', '"reach", { value: 7');
  assert.equal((await b.core.apply(edited)).ok, true);
  assert.equal(b.core.run, s);
  s.page.run.runUntil(1);
  s.scrub(0.25);
  assert.deepEqual([b.core.text, b.core.loaded.source, b.core.canUndo], [UNWIRED, UNWIRED, true]);
  s.scrub(1);
  assert.equal(b.core.text, edited);
});

/** The lens whose first radius build-time code reads from focus. */
const built = (t) => t.replace("radius: 12,", "radius: 4 + $.focus,");

test("replay of a log reproduces its text edits: a build-time param set after an Apply replays", async () => {
  const d = await lens();
  d.play();
  assert.equal((await d.core.apply(built(d.core.text))).ok, true);
  d.play();
  const applied = moment(d, "bench");
  assert.deepEqual(d.core.run.setParam("bench", "focus", 9), []);
  assert.equal(radius(d), 13);
  d.play();
  await replays(d, d.initial);
  d.core.run.scrub(applied.T);
  assert.equal(radius(d), 9);
  d.core.run.scrub(0.01);
  assert.equal(radius(d), 12);
  d.core.run.scrub(d.core.run.snapshot().head);
  assert.equal(radius(d), 13);
});

test("a Grip at a past moment writes into the text shown there, never a later one", async () => {
  const d = await lens();
  d.play();
  const start = moment(d, "bench");
  assert.equal((await d.core.apply(moveSecond(d.core.text))).ok, true);
  d.play();
  d.core.run.scrub(start.T);
  assert.equal(d.core.text, start.was.text);
  await widen(d);
  assert.equal(d.core.text, start.was.text.replace("radius: 12,", "radius: 17,"));
  assert.equal(run(d).later, null);
});

test("a moment in the middle of a drag shows the preview over the text it was dragged on, and a Grip there writes that text", async () => {
  const d = await lens();
  d.play();
  grip(d, [42, 40], "preview");
  grip(d, [45, 40], "preview");
  d.play(2);
  const mid = moment(d, "bench");
  d.play(2);
  grip(d, [47, 40], "preview");
  await written(d, () => grip(d, [47, 40], "commit"));
  d.play();
  d.core.run.scrub(mid.T);
  same(shown(d, "bench"), mid.was, "mid-drag");
  assert.equal(radius(d), 15);
  assert.deepEqual(d.core.run.page.grips().filter((g) => g.disabled), []);
  grip(d, [45, 40], "preview");
  await written(d, () => grip(d, [46, 40], "commit"));
  assert.equal(d.core.text, mid.was.text.replace("radius: 12,", "radius: 16,"));
});

test("a scrub during a drag cancels it first, so no preview is left in force at the head", async () => {
  const d = await lens();
  d.play();
  grip(d, [42, 40], "preview");
  grip(d, [47, 40], "preview");
  d.play(2);
  assert.equal(radius(d), 17);
  d.core.run.scrub(0.016);
  assert.equal(radius(d), 12);
  d.core.run.resume();
  for (let i = 0; i < 100 && run(d).later; i++) d.play(1);
  assert.equal(radius(d), 12);
  assert.equal(d.core.run.textInForce(), true);
  await replays(d, d.initial);
});

// ---- Grotesk, where it was reported: scrubbing back kept the old sample text and showed the new width ----

const GALLERY = `${ROOT}examples/gallery`;
/** The gallery's packages draw much more than a fixture: their views are not checked here at each text built. */
const unchecked = { ...env, renderCheck: async () => [] };
/** The gallery's workbench file on a display clock, for a scrub test of a workbench whose own clock is "none". */
const display = (t) => t.replace('.clock("none")', '.clock("display")');
async function gallery(folder, pkg, edit = (t) => t) {
  const d = desk(unchecked);
  d.core.add({ packages: { [pkg]: readPackageDir(`${GALLERY}/${folder}/${pkg}`) }, glue: { path: "workbench.js", text: edit(readFileSync(`${GALLERY}/${folder}/workbench.js`, "utf8")) } });
  await d.core.open();
  assert.deepEqual(d.core.diagnostics().filter((x) => x.severity === "error").map((x) => x.text), []);
  d.play(3);
  return { ...d, initial: d.core.loaded };
}
/** The panel's width slider: a preview as it moves, a commit at its release, which writes the Program. */
async function slideWidth(d, value) {
  const send = (phase) => assert.deepEqual(d.core.run.viewEvent("regular", "wb-param", { param: "width", value, phase }, "panel"), []);
  send("preview");
  d.play(1);
  await written(d, () => send("commit"));
}
const face = (d) => ({ text: run(d).state("regular").text, width: run(d).params("regular").width, written: /\.param\("width", \{ value: ([\d.]+),/.exec(d.core.text)[1] });

test("Grotesk: type text, then slide the width: a scrub before both, between them and after shows each moment", async () => {
  const d = await gallery("grotesk", "grotesk", display);
  const start = moment(d, "regular");
  assert.deepEqual(d.core.run.control("regular.text", { value: "Abc" }), []);
  d.play();
  const typed = moment(d, "regular");
  await slideWidth(d, 1.3);
  d.play();
  const wide = moment(d, "regular");
  assert.deepEqual(face(d), { text: "Abc", width: 1.3, written: "1.3" });
  d.core.run.pause();
  const head = d.core.run.snapshot().head, before = whole(d);
  for (const [m, want] of [[start, { text: "Hamburgefonstiv", width: 1, written: "1" }], [typed, { text: "Abc", width: 1, written: "1" }], [wide, { text: "Abc", width: 1.3, written: "1.3" }], [start, { text: "Hamburgefonstiv", width: 1, written: "1" }]]) {
    d.core.run.scrub(m.T);
    assert.deepEqual(face(d), want);
    same(shown(d, "regular"), m.was, "Grotesk");
    assert.equal(d.core.run.viewSnapshot("regular", "panel").params.width, want.width, "the panel's slider");
  }
  d.core.run.scrub(head);
  assert.deepEqual(whole(d), before);
  await replays(d, d.initial, unchecked);
});

test("Grotesk: a param field in the Parts view and the panel's slider behave the same under a scrub", async () => {
  const set = {
    field: async (d) => assert.deepEqual(d.core.run.setParam("regular", "width", 1.3), []),
    slider: (d) => slideWidth(d, 1.3),
  };
  const seen = {};
  for (const [name, act] of Object.entries(set)) {
    const d = await gallery("grotesk", "grotesk", display);
    const start = moment(d, "regular");
    await act(d);
    d.play();
    d.core.run.pause();
    const head = d.core.run.snapshot().head;
    seen[name] = [start.T, head, start.T, head].map((T) => { d.core.run.scrub(T); return [run(d).params("regular").width, run(d).state("regular").width]; });
  }
  assert.deepEqual(seen.field, seen.slider);
  assert.deepEqual(seen.field.map((x) => x[0]), [1, 1.3, 1, 1.3]);
});

// ---- the gallery's Lens Bench and Grotesk with no clock: each input is its own instant, and there is no timeline ----

test("Lens Bench with no clock: a bound slider, a param field, an Apply and an undo each have their moment, and a scrub moves nothing", async () => {
  const d = await gallery("lens-bench", "lensbench");
  assert.equal(run(d).clock, "none");
  const moments = [moment(d, "sonnar")];
  const note = () => { d.play(2); moments.push(moment(d, "sonnar")); };
  await written(d, () => assert.deepEqual(d.core.run.control("sonnar.fnumber", { value: 4 }), []));
  note();
  assert.deepEqual(d.core.run.setParam("sonnar", "sensor", 36), []);
  note();
  assert.equal((await d.core.apply(d.core.text.replace("radius: 57.0", "radius: 60.0"))).ok, true);
  note();
  assert.equal((await d.core.undo()).ok, true);
  note();
  assert.deepEqual(moments.map((m) => [m.was.params.fnumber, m.was.params.sensor, m.was.record.surface[0].radius]), [[2, 43.27, 57], [4, 43.27, 57], [4, 36, 57], [4, 36, 60], [4, 36, 57]]);
  assert.equal(new Set(moments.map((m) => qText({ n: Math.round(m.T * 1000), d: 1000 }))).size, 5, "a moment of its own each");
  d.core.run.pause();
  assert.equal(d.core.run.snapshot().timeline, false, "no scrubber for it");
  const before = whole(d), now = shown(d, "sonnar");
  for (const i of [0, 3, 1, 4, 2, 0]) d.core.run.scrub(moments[i].T);
  assert.deepEqual(whole(d), before, "a scrub is refused: the log, the later history and T stand");
  same(shown(d, "sonnar"), now, "after the scrubs");
  assert.equal(run(d).checkpoints.length, 1, "no checkpoint was kept for a rewind");
  await replays(d, d.initial, unchecked);
});

test("Grotesk as shipped has clock none: the same inputs leave it with no timeline, and it replays", async () => {
  const d = await gallery("grotesk", "grotesk");
  assert.equal(run(d).clock, "none");
  assert.deepEqual(d.core.run.control("regular.text", { value: "Abc" }), []);
  d.play();
  await slideWidth(d, 1.3);
  d.play();
  assert.deepEqual(face(d), { text: "Abc", width: 1.3, written: "1.3" });
  assert.equal(d.core.run.snapshot().timeline, false);
  const before = whole(d);
  d.core.run.scrub(0);
  assert.deepEqual(whole(d), before);
  assert.deepEqual(face(d), { text: "Abc", width: 1.3, written: "1.3" });
  assert.equal((await d.core.undo()).ok, true, "undo is its history");
  assert.equal(face(d).written, "1");
  await replays(d, d.initial, unchecked);
});

test("a write waiting for its build when the timeline moves to another text keeps nothing", async () => {
  const d = await lens();
  d.play();
  const start = moment(d, "bench");
  assert.equal((await d.core.apply(moveSecond(d.core.text))).ok, true);
  d.play();
  const moved = d.core.text;
  const waiting = d.core.apply(moved.replace("radius: 20", "radius: 22"));
  d.core.run.scrub(start.T);
  const r = await waiting;
  assert.deepEqual([r.ok, r.stale], [false, true]);
  assert.equal(d.core.text, start.was.text);
  assert.ok(run(d).later);
  d.core.run.scrub(d.core.run.snapshot().head);
  assert.equal(d.core.text, moved);
});

test("a workbench opened after a scrub knows nothing of the earlier one's moments", async () => {
  const { d, released } = await played();
  d.core.run.scrub(released.T);
  await d.core.openPreset("lens", "examples/bench.js");
  assert.deepEqual([d.core.canUndo, d.core.canRedo], [false, false]);
  assert.equal(d.core.text, d.initial.source);
});

test("a build of the text that a replay needs names a text that does not build", async () => {
  const d = await lens();
  const log = { inputs: [{ kind: "rebuild", part: "bench", T: "1", record: {}, text: "this is not JavaScript (" }] };
  await assert.rejects(replayBuild(d.initial, log, env), /does not build/);
  assert.equal((await reloadText(d.initial, d.initial.source, env)).composed !== null, true);
});
