// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// A page input made while the run is paused takes effect only when the run next runs, so a drag after a scrub back
// showed nothing at all: the thing did not move, T stood, and the scrubber jumped to its end (Ben, 2026-11-30, issue
// pgJWoG). The snapshot says an input is waiting, for the status line. On examples/drag, and on the views fixture,
// whose field takes a Control (it waits) and a Grip (in force at once).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench } from "../../../core/load.js";
import { createSession } from "../session.js";
import { frames } from "../../fixtures/bench.js";
import { env, survey } from "./examples-fixture.js";

const read = (p) => readPackageDir(fileURLToPath(new URL(`../../../../examples/${p}`, import.meta.url)));
const text = (p) => ({ path: "workbench.js", text: readFileSync(fileURLToPath(new URL(`../../../../examples/${p}/workbench.js`, import.meta.url)), "utf8") });

async function open(packages, workbench) {
  const loaded = await loadWorkbench({ packages: Object.fromEntries(packages.map((p) => [p, read(`${workbench}/${p}`)])), glue: text(workbench) }, env);
  const f = frames();
  const session = createSession(loaded, { requestFrame: f.requestFrame });
  session.page.unlock();
  session.start();
  let ms = 0;
  f.tick(ms);
  const play = (n = 30) => { for (let i = 0; i < n; i++) f.tick(ms += 16); };
  return { session, run: session.page.run, play };
}
const drag = () => open(["shelf", "yard"], "drag");
const waiting = (b) => b.session.snapshot().waiting;
const move = (b, phase = "commit") => assert.deepEqual(b.session.viewEvent("list", "wb-control", { control: "move", value: { id: 1, shelf: 2, phase }, phase }, "list"), []);
const shelf = (b) => b.run.state("list").books[0].shelf;

test("a drag after a scrub back shows nothing until the run runs, and the snapshot says an input waits", async () => {
  const b = await drag();
  b.play();
  b.session.scrub(b.run.seconds / 2);
  assert.equal(waiting(b), false, "what the scrub kept to play again is not waiting");
  move(b, "preview");
  move(b);
  b.play(5);
  assert.equal(shelf(b), 0, "paused: the book has not moved");
  assert.equal(waiting(b), true);
  b.session.resume();
  assert.equal(waiting(b), false, "a running run is about to take it");
  b.play(10);
  assert.equal(shelf(b), 2);
  b.session.pause();
  assert.equal(waiting(b), false);
});

test("a scrub back past a waiting input takes it off the wait", async () => {
  const b = await drag();
  b.play();
  b.session.pause();
  move(b);
  assert.equal(waiting(b), true);
  b.session.scrub(b.run.seconds / 2);
  assert.equal(waiting(b), false);
});

test("a refused input waits for nothing", async () => {
  const b = await drag();
  b.play();
  b.session.pause();
  assert.equal(waiting(b), false);
  assert.equal(b.session.viewEvent("list", "wb-control", { control: "move", value: { id: "x" } }, "list")[0].code, "N012");
  assert.equal(waiting(b), false);
});

test("what is in force at once waits for nothing (a Grip), and a Control's record does", async () => {
  const b = await open(["dots", "badge"], "views");
  b.play();
  b.session.pause();
  const grip = (detail) => assert.deepEqual(b.session.viewEvent("plot", "wb-grip", { grip: "move", index: 0, ...detail }, "field"), []);
  grip({ at: [60, 60], phase: "preview" });
  b.play(2);
  grip({ at: [60, 60], phase: "commit" });
  assert.equal(waiting(b), false);
  assert.deepEqual(b.session.viewEvent("plot", "wb-control", { control: "poke", value: { value: 1 } }, "field"), []);
  assert.equal(waiting(b), true);
});

test("a key held while the run pauses and let go there waits too", async () => {
  const loaded = await survey();
  const f = frames();
  const session = createSession(loaded, { requestFrame: f.requestFrame });
  session.page.unlock();
  session.start();
  f.tick(0);
  f.tick(16);
  session.pause();
  assert.equal(session.snapshot().waiting, false);
  assert.equal(session.key({ type: "keydown", code: "ArrowRight" }), true);
  assert.equal(session.snapshot().waiting, true);
});

test("a held key the window's blur lets go while paused waits too, and the panels are told", async () => {
  const f = frames();
  let told = 0;
  const session = createSession(await survey(), { requestFrame: f.requestFrame, onFrame: () => { told++; } });
  session.page.unlock();
  session.start();
  f.tick(0);
  assert.equal(session.key({ type: "keydown", code: "ArrowRight" }), true);
  for (let i = 1; i <= 5; i++) f.tick(i * 16);
  session.pause();
  assert.equal(session.snapshot().waiting, false);
  const before = told;
  session.blur();
  assert.equal(session.snapshot().waiting, true);
  assert.ok(told > before);
});
