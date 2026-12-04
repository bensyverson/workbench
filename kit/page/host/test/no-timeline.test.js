// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// The timeline follows the clock source (Ben, 2026-12-04; project/2026-12-02-timeline-holds-the-program-design.md,
// "Narrowed 2026-12-04"): a workbench whose clock is "none" has no scrubber, no transport and no rewind (its history is
// the text's undo), and its input log still replays; one on a display clock scrubs back to that moment's values and
// state, as before. On the lens-plus-camera fixture (still-fixture.js): neither a game nor a founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { replay } from "../../../run/index.js";
import { loadWorkbench } from "../../../core/load.js";
import { createSession } from "../session.js";
import { transportShown } from "../status-time.js";
import { frames } from "../../fixtures/bench.js";
import { env } from "./examples-fixture.js";
import { stillPackages, stillGlue } from "./still-fixture.js";

const load = async (clock) => loadWorkbench({ packages: await stillPackages(), glue: { path: "workbench.js", text: stillGlue(clock) } }, env);
function start(loaded) {
  const f = frames();
  const session = createSession(loaded, { requestFrame: f.requestFrame });
  session.page.unlock();
  session.start(); f.tick(0); f.tick(16);
  return { session, f, run: session.page.run };
}
const knob = (b, value) => assert.deepEqual(b.session.viewEvent("l", "wb-control", { control: "focal", value: { value } }), []);

test("clock none: the snapshot says there is no timeline, and a scrub moves nothing", async () => {
  const b = start(await load());
  knob(b, 85);
  knob(b, 120);
  const was = JSON.stringify({ T: b.run.seconds, hashes: b.run.hashes, log: b.run.log.inputs, l: b.run.state("l") });
  assert.equal(b.session.snapshot().timeline, false);
  b.session.scrub(0);
  b.session.scrub(1e9);
  assert.equal(JSON.stringify({ T: b.run.seconds, hashes: b.run.hashes, log: b.run.log.inputs, l: b.run.state("l") }), was, "no rewind, nothing held, nothing logged");
  assert.equal(b.run.later, null);
  assert.equal(b.run.checkpoints.length, 1, "and the run kept no checkpoint for one");
});

test("clock none: the record replays to the same hashes, and an input made after a scrub attempt is taken as ever", async () => {
  const loaded = await load();
  const b = start(loaded);
  knob(b, 85);
  b.session.scrub(0);
  knob(b, 120);
  assert.deepEqual([b.run.state("l").focal, b.run.state("c").focal], [120, 120]);
  const r = replay(loaded.composed, { runtimes: loaded.runtimes, packages: loaded.packages.map((p) => p.loaded) }, JSON.parse(JSON.stringify(b.run.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
});

test("a display clock: the snapshot has a timeline, and a scrub back shows that moment's values and state", async () => {
  const b = start(await load(""));
  assert.equal(b.session.snapshot().timeline, true);
  b.f.tick(300);
  const before = b.run.seconds;
  knob(b, 85);
  b.f.tick(600);
  assert.equal(b.run.state("l").focal, 85);
  b.session.scrub(before / 2);
  assert.equal(b.run.state("l").focal, 50, "the state of that moment");
  assert.ok(b.run.seconds < before);
  b.session.scrub(1e9);
  assert.equal(b.run.state("l").focal, 85, "and forward again");
});

test("the transport and the scrubber show only with a timeline; a halted page keeps Resume", () => {
  const status = (halted) => ({ halted });
  assert.deepEqual(transportShown({ timeline: true, status: status(null) }), { transport: true, scrub: true });
  assert.deepEqual(transportShown({ timeline: false, status: status(null) }), { transport: false, scrub: false });
  assert.deepEqual(transportShown({ timeline: false, status: status({ code: "H004" }) }), { transport: true, scrub: false });
});
