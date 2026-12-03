// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// Scrubbing keeps what a person played (Ben, 2026-11-30, issue GNonB7): the session's scrub holds the later history
// (kit/run's `rewind` with `keepLater`), scrubbing forward and Resume play it back, and the first new input or edit
// made from an earlier point discards it. A refused one discards nothing, and what the kit sends or puts in force on
// its own does not either. On examples/drag, the views fixture, the survey's rover and the lens bench: no founding one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, loadPreset, reloadText } from "../../../core/load.js";
import { createEditor, rebuildWith } from "../../../core/editor.js";
import { textFileOf } from "../../../core/text-file.js";
import { replay } from "../../../run/index.js";
import { createSession } from "../session.js";
import { frames } from "../../fixtures/bench.js";
import { env, preset, lensPackage } from "./examples-fixture.js";

const read = (p) => readPackageDir(fileURLToPath(new URL(`../../../../examples/${p}`, import.meta.url)));
const text = (p) => ({ path: "workbench.js", text: readFileSync(fileURLToPath(new URL(`../../../../examples/${p}/workbench.js`, import.meta.url)), "utf8") });

/** A session on a load, unlocked and ticked by hand: `play(n)` gives n display frames. */
function open(loaded, more = {}) {
  const f = frames();
  const commits = [];
  const session = createSession(loaded, { requestFrame: f.requestFrame, onCommit: (c) => commits.push(c), ...more });
  session.page.unlock();
  session.start();
  let ms = 0;
  const run = session.page.run;
  f.tick(ms);
  return { loaded, session, run, commits, play: (n = 30) => { for (let i = 0; i < n; i++) f.tick(ms += 16); } };
}
const drag = async () => open(await loadWorkbench({ packages: { shelf: read("drag/shelf"), yard: read("drag/yard") }, glue: text("drag") }, env));
const views = async () => open(await loadWorkbench({ packages: { dots: read("views/dots"), badge: read("views/badge") }, glue: text("views") }, env));
const rover = async () => open(await preset("rover", "examples/scout.js"));

const move = (b, id, shelf, phase = "commit") => assert.deepEqual(b.session.viewEvent("list", "wb-control", { control: "move", value: { id, shelf, phase } }, "list"), []);
const shelfOf = (b, id) => b.run.state("list").books.find((x) => x.id === id).shelf;
const controls = (b) => b.run.log.inputs.filter((e) => e.kind === "control").map((e) => e.value.shelf);
/** The run's record replays. */
const replays = (b) => {
  const r = replay(b.loaded.composed, { runtimes: b.loaded.runtimes, packages: b.loaded.packages.map((p) => p.loaded), ...(b.loaded.rebuild ? { build: b.loaded.rebuild } : {}) }, JSON.parse(JSON.stringify(b.run.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
};

/** Plays, moves book 1 to shelf 2, plays on; returns the T before the move and the head. */
async function moved() {
  const b = await drag();
  b.play();
  const before = b.run.seconds;
  move(b, 1, 2);
  b.play();
  assert.equal(shelfOf(b, 1), 2);
  return { b, before, head: b.session.snapshot().head, hashes: [...b.run.hashes] };
}

test("examples/drag: move a book, scrub back, scrub forward to the head: the book has moved", async () => {
  const { b, before, head, hashes } = await moved();
  b.session.scrub(before / 2);
  assert.equal(shelfOf(b, 1), 0);
  assert.equal(b.session.snapshot().head, head, "the scrubber's top stays while a person looks back");
  assert.equal(b.session.viewSnapshot("list", "list").status.live, false);
  replays(b);
  b.session.scrub(head);
  assert.equal(b.run.later, null);
  assert.equal(shelfOf(b, 1), 2);
  assert.deepEqual(b.run.hashes, hashes);
  assert.equal(b.session.viewSnapshot("list", "list").status.live, true);
  replays(b);
});

test("scrub back then Resume plays the history to the same hashes", async () => {
  const { b, before, hashes } = await moved();
  b.session.scrub(before / 2);
  b.session.resume();
  b.play(80);
  assert.equal(shelfOf(b, 1), 2);
  assert.deepEqual(b.run.hashes.slice(0, hashes.length), hashes);
  replays(b);
});

test("a new input after a scrub back drops what came later, and it does not come back", async () => {
  const { b, before } = await moved();
  b.session.scrub(before / 2);
  move(b, 2, 1);
  const at = b.run.seconds;
  assert.equal(b.run.later, null);
  assert.ok(b.session.snapshot().head <= at + 0.002, "the top is the run's T");
  b.session.resume();
  b.play(60);
  assert.equal(shelfOf(b, 1), 0, "the first move is gone");
  assert.equal(shelfOf(b, 2), 1);
  assert.deepEqual(controls(b), [1]);
  replays(b);
  b.session.scrub(0);
  b.session.scrub(1e9);
  assert.equal(shelfOf(b, 1), 0);
  replays(b);
});

test("a refused input while scrubbed back keeps the history", async () => {
  const { b, before, head, hashes } = await moved();
  b.session.scrub(before / 2);
  assert.equal(b.session.viewEvent("list", "wb-control", { control: "move", value: { id: "x" } }, "list")[0].code, "N012");
  assert.throws(() => b.session.control("nope", {}), /no Control 'nope'/);
  assert.equal(b.session.snapshot().head, head);
  b.session.scrub(head);
  assert.deepEqual(b.run.hashes, hashes);
});

test("a param edit: one the run refuses keeps the history, one it takes discards it", async () => {
  const b = await rover();
  b.play();
  assert.deepEqual(b.session.setParam("scout", "speed", 10), []);
  b.play();
  const head = b.session.snapshot().head;
  b.session.scrub(0.1);
  assert.equal(b.session.setParam("scout", "speed", 1e9)[0].code, "N008");
  assert.equal(b.session.snapshot().head, head);
  assert.deepEqual(b.session.setParam("scout", "speed", 12), []);
  assert.equal(b.run.later, null);
  assert.ok(b.session.snapshot().head < head);
  b.session.resume();
  b.play(60);
  assert.equal(b.run.params("scout").speed, 12);
  replays(b);
});

test("a key played while scrubbed back is a new input", async () => {
  const b = await rover();
  b.play();
  b.session.key({ type: "keydown", code: "ArrowRight" });
  b.play(2);
  b.session.key({ type: "keyup", code: "ArrowRight" });
  b.play();
  b.session.scrub(0.1);
  assert.ok(b.run.later);
  assert.equal(b.session.key({ type: "keydown", code: "KeyP" }), false, "not the page's key");
  assert.ok(b.run.later);
  b.session.page.blur();
  assert.ok(b.run.later, "a blur with nothing held plays nothing");
  assert.equal(b.session.key({ type: "keydown", code: "ArrowUp" }), true);
  assert.equal(b.run.later, null);
  replays(b);
});

test("what the kit's own cancel of a held view drag logs after a scrub discards nothing", async () => {
  const { b, before, head } = await moved();
  b.session.scrub(before / 2);
  b.session.keepingLater(() => move(b, 1, -1, "cancel"));
  assert.equal(b.session.snapshot().head, head);
  b.session.scrub(head);
  assert.equal(shelfOf(b, 1), 2);
  replays(b);
});

const gripAt = (b) => b.session.viewSnapshot("plot", "field").grips[0].at;
const grip = (b, detail) => b.session.viewEvent("plot", "wb-grip", { grip: "move", index: 0, ...detail });

test("a Grip's preview while scrubbed back discards the history; a cancel with nothing held does not", async () => {
  const b = await views();
  b.play();
  assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 1 } }, "field"), [], "the poke is taken");
  grip(b, { at: [60, 60] });
  b.play();
  b.session.scrub(0.05);
  assert.ok(b.run.later);
  assert.deepEqual(grip(b, { phase: "cancel" }), []);
  assert.ok(b.run.later);
  const [x, y] = gripAt(b);
  assert.deepEqual(grip(b, { at: [x, y], phase: "preview" }), []);
  assert.deepEqual(grip(b, { at: [x + 5, y], phase: "preview" }), []);
  b.play(1);
  assert.equal(b.run.later, null);
});

test("a Grip pressed and let go in place while scrubbed back logs nothing, commits nothing and keeps the history", async () => {
  const b = await views();
  b.play();
  grip(b, { at: [60, 60] });
  b.play();
  b.session.scrub(0.05);
  const head = b.session.snapshot().head, logged = b.run.log.inputs.length, commits = b.commits.length;
  const at = gripAt(b);
  assert.deepEqual(grip(b, { at, phase: "preview" }), []);
  b.play(1);
  assert.deepEqual(grip(b, { at, phase: "commit" }), []);
  assert.equal(b.session.snapshot().head, head);
  assert.ok(b.run.later);
  assert.equal(b.run.log.inputs.length, logged);
  assert.equal(b.commits.length, commits);
});

test("an Apply with the run on an instant discards the history and plays none of it", async () => {
  const b = await rover();
  b.session.pause();
  b.session.step();
  assert.deepEqual(b.session.setParam("scout", "speed", 12), []);
  assert.deepEqual(b.session.setParam("scout", "speed", 14), []);
  b.session.scrub(0);
  assert.ok(b.run.later);
  const next = await reloadText(b.loaded, `${b.loaded.source}\n// edited\n`, env);
  assert.deepEqual(b.session.install(next), { ok: true });
  assert.equal(b.run.later, null);
  assert.deepEqual(b.run.log.inputs.filter((e) => e.kind === "param"), []);
  b.session.resume();
  b.play(30);
  assert.deepEqual(b.run.log.inputs.filter((e) => e.kind === "param"), []);
});

test("an argument's preview still waiting for its frame when the person scrubs is dropped with the drags", async () => {
  const b = await views();
  b.play();
  grip(b, { at: [60, 60] });
  b.play();
  assert.deepEqual(b.session.viewEvent("plot", "wb-edit", { to: "arg.plot.dot#0:0.at", value: [10, 10], phase: "preview" }, "field"), []);
  b.session.scrub(0.05);
  const head = b.session.snapshot().head;
  b.play(1);
  assert.equal(b.session.snapshot().head, head);
  assert.ok(b.run.later);
});

const LENS = lensPackage();
/** The lens bench with an editor whose commits write back, as the page runs it. */
async function lensBench(source) {
  const loaded = await loadPreset({ packages: { lens: LENS }, package: "lens", example: "examples/bench.js" }, env);
  const current = { loaded, session: null };
  let editor = null;
  const b = open(loaded, { onCommit: (c) => editor.write(c) });
  current.session = b.session;
  editor = createEditor({
    text: source ?? loaded.source, textFile: textFileOf(loaded),
    recordOf: (part) => b.session.recordOf(part), inForce: () => b.session.textInForce(),
    rebuild: rebuildWith({ reload: (t) => reloadText(current.loaded, t, env), current: () => current, remount: () => {} }),
  });
  return { ...b, editor };
}
const settle = async () => { for (let i = 0; i < 5; i++) await new Promise((r) => setTimeout(r, 0)); };
const radius = (b) => b.session.recordOf("bench").lens[0].radius;
/** The first lens's radius dragged out by 5, released and written back. */
async function widen(b) {
  const send = (at, phase) => assert.deepEqual(b.session.viewEvent("bench", "wb-grip", { grip: "radius", index: 0, at, phase }, "bench"), []);
  send([42, 40], "preview");
  send([47, 40], "preview");
  b.play(1);
  send([47, 40], "commit");
  await settle();
  b.play();
}

// Changed with the timeline holding the Program (2026-12-02): a scrub back used to put the text in force again
test("scrubbing back past a write-back shows the text before it, and forward again, or Resume, the written one", async () => {
  const b = await lensBench();
  b.play();
  const before = b.run.seconds;
  const was = radius(b), first = b.session.texts.bench;
  b.play(2);
  await widen(b);
  const wide = radius(b), written = b.session.texts.bench;
  assert.notEqual(wide, was);
  assert.notEqual(written, first);
  const head = b.session.snapshot().head;
  b.session.scrub(before / 2);
  assert.deepEqual([radius(b), b.session.texts.bench], [was, first]);
  assert.equal(b.session.snapshot().head, head);
  assert.ok(b.run.later);
  b.session.scrub(head);
  assert.deepEqual([radius(b), b.session.texts.bench], [wide, written]);
  replays(b);
  b.session.scrub(before / 4);
  b.session.resume();
  b.play(90);
  assert.deepEqual([radius(b), b.session.texts.bench], [wide, written]);
  replays(b);
});

test("an Apply and an undo from an earlier point discard the history; an Apply that does not build, or of the text in force, does not", async () => {
  const b = await lensBench();
  b.play();
  await widen(b);
  b.session.scrub(0.1);
  const head = b.session.snapshot().head;
  assert.equal((await b.editor.apply(`${b.editor.text}\nthis is not JavaScript (`)).ok, false);
  assert.equal((await b.editor.apply(b.editor.text)).changed, false);
  assert.equal(b.session.snapshot().head, head);
  assert.ok(b.run.later);
  assert.equal((await b.editor.undo()).ok, true);
  assert.equal(b.run.later, null);
  assert.ok(b.session.snapshot().head < head);
  replays(b);
  b.play();
  b.session.resume();
  b.play();
  b.session.scrub(0.05);
  assert.ok(b.run.later);
  assert.equal((await b.editor.apply(b.editor.text.replace(/radius: \d+, at: \[30, 40\]/, "radius: 9, at: [30, 40]"))).ok, true);
  assert.equal(b.run.later, null);
  assert.equal(radius(b), 9);
  replays(b);
});
