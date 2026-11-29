// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// The page reads the run's clock source from the composed record (kit/compose's clock.js; the view contract draft,
// "Clocks") instead of assuming a display drives it. With clock "none" its display frames still paint and move nothing:
// no frame is logged, T stands, and a page input steps the run at once, at its own stamp. With clock "display" it is
// the page it was. The workbench is a lens bench with one focal-length knob: nothing in it animates.
import { test } from "node:test";
import assert from "node:assert/strict";
import { compose, page } from "../../compose/index.js";
import { defineUI } from "../../define/index.js";
import { tiny } from "../../run/test/helpers.js";
import { createPage } from "../index.js";
import { fakeContext, frames } from "../fixtures/bench.js";

/** A lens bench on a demand clock, its `focal` Control wired, on a page. @param {string} [clock] */
function lensPage(clock) {
  const t = tiny("lens", { state: { focal: "f64", n: "f64" }, inputs: false, ports: { in: { focal: { seam: "Event<{ value: f64 }>" } } } },
    { clock: () => ({ demand: true }), init: () => ({ focal: 50, n: 0 }), events: { in: { focal: 8 } }, step: (s, c) => ({ focal: c.inputs.focal.length ? c.inputs.focal.at(-1).value : s.focal, n: s.n + 1 }) });
  const packages = [{ name: "lens", ui: defineUI(t.grammar, { controls: { focal: { kind: "number", min: 10, max: 300, value: 50 } } }) }];
  const bench = t.grammar("bench");
  let c = compose("still").part(bench).wire(page.out.focal, bench.in.focal);
  if (clock) c = c.clock(clock);
  const composed = c.build({ runtimes: [t.runtime], packages });
  const f = frames();
  const pg = createPage({ composed, runtimes: [t.runtime], packages, context: fakeContext(), requestFrame: f.requestFrame });
  return { pg, f };
}
const kinds = (pg) => pg.run.log.inputs.map((e) => e.kind);

test("clock none: the page's display frames log nothing and leave T where it is", () => {
  const { pg, f } = lensPage("none");
  pg.start();
  for (const ms of [0, 16, 32, 48, 1000, 5000]) f.tick(ms);
  assert.equal(pg.run.seconds, 0);
  assert.deepEqual(kinds(pg), []);
  assert.deepEqual(pg.run.hashes.map((h) => h.T), ["0"], "the instant at 0 is made at the first frame, so the page shows its first state at load (issue EVZck1), and no other");
  assert.equal(pg.status().clock, "none");
});

test("clock none: a Control's change steps the run at once, at its own stamp, with no frame between", () => {
  const { pg, f } = lensPage("none");
  pg.start();
  f.tick(0); f.tick(16);
  pg.control("focal", { value: 85 }, { timeStamp: 900 });
  assert.equal(pg.run.state("bench").focal, 85, "in force before any frame");
  const before = pg.run.state("bench").n;
  pg.control("focal", { value: 135 });
  assert.equal(pg.run.state("bench").focal, 135);
  assert.equal(pg.run.state("bench").n, before + 1, "one step per input");
  assert.deepEqual(kinds(pg), ["control", "control"]);
  const [a, b] = pg.run.log.inputs.map((e) => e.T);
  assert.notEqual(a, b, "each input has its own stamp, in order");
  f.tick(32); f.tick(5000);
  assert.deepEqual(kinds(pg), ["control", "control"], "later frames log nothing");
  assert.equal(pg.run.state("bench").n, before + 1);
});

test("clock none: a device time is no stamp (nothing maps wall time onto T): stampOf gives the next stamp after T", () => {
  const { pg, f } = lensPage("none");
  pg.start();
  f.tick(1000); f.tick(1016);
  assert.equal(pg.stampOf(1500), pg.stampOf(90000));
  assert.ok(pg.stampOf(1500) > pg.run.seconds);
  assert.ok(pg.stampOf(1500) <= pg.run.seconds + 0.001 + 1e-9);
});

test("clock display, declared or not: the page is driven by its frames as before", () => {
  for (const clock of [undefined, "display"]) {
    const { pg, f } = lensPage(clock);
    pg.start();
    f.tick(0); f.tick(16); f.tick(32);
    assert.ok(pg.run.seconds > 0, String(clock));
    assert.ok(kinds(pg).includes("frame"));
    assert.equal(pg.status().clock, "display");
    pg.control("focal", { value: 85 }, { timeStamp: 40 });
    assert.equal(pg.run.state("bench").focal, 50, "a device-stamped input waits for the frame that reaches its stamp");
    f.tick(64);
    assert.equal(pg.run.state("bench").focal, 85);
  }
});
