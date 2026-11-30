// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// The run's clock source, declared in the workbench file and carried by the composed record: `.clock("display")` or
// `.clock("none")`, display when the file declares none. The refusals (S122, S123, B004, B006) are s-codes.test.js's
// and b-codes.test.js's. The parts are a lens and a camera, two packages with nothing to animate.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { tiny } from "../../run/test/helpers.js";
import { composedOf, CLOCKS, CLOCK_DEFAULT } from "../index.js";
import { check, errors, tiny as bare, out, port, spokenInItsOwnWords, workbench } from "./helpers.js";

const DEMAND = { demand: true };
/** A lens (an output from its size) and a camera that reads it, wired; `runtimes: false` registers neither's runtime. */
function bench({ lensClock = DEMAND, cameraClock = DEMAND, runtimes = true } = {}) {
  let lens, camera;
  if (runtimes) {
    const L = tiny("lens", { state: { f: "f64" }, inputs: false, ports: { out: { f: { seam: "f64", from: "f" } } } }, { clock: () => lensClock, init: (r) => ({ f: r.size ?? 50 }), step: (s) => s });
    const C = tiny("camera", { state: { f: "f64" }, ports: { in: { f: { seam: "f64", default: 0 } } } }, { clock: () => cameraClock, init: () => ({ f: 0 }), step: (s, c) => ({ f: c.inputs.f }) });
    lens = L.grammar("lens").size(35);
    camera = C.grammar("camera");
  } else {
    lens = bare("lens", { out: { f: out("f64") } })("lens");
    camera = bare("camera", { in: { f: port("f64") } })("camera");
  }
  return () => workbench("still").part(lens).part(camera).wire(lens.out.f, camera.in.f).show(camera);
}
const clockOf = (w) => composedOf(w.build()).composed.clock;

test("the clock sources are a typed constant set: display and none, and display is the default", () => {
  assert.deepEqual(CLOCKS, { display: "display", none: "none" });
  assert.ok(Object.isFrozen(CLOCKS));
  assert.equal(CLOCK_DEFAULT, CLOCKS.display);
});

test("a file that declares no clock composes with clock display", () => {
  assert.equal(clockOf(bench()()), "display");
  assert.equal(clockOf(bench({ runtimes: false })()), "display", "with no runtimes too");
});

test(".clock(\"none\") beside demand parts is carried by the record, with no diagnostic; .clock(\"display\") says the default out loud", () => {
  const w = bench()().clock("none");
  assert.deepEqual(check(w), []);
  assert.equal(clockOf(w), "none");
  assert.equal(clockOf(bench()().clock(CLOCKS.none)), "none", "the constant is the string");
  assert.equal(clockOf(bench()().clock("display")), "display");
  assert.deepEqual(errors(check(bench({ lensClock: { tick: 1 / 30 } })().clock("display"))), []);
});

test("S123 names every part that must tick, one diagnostic each with its fixes, and none when the file declares display or nothing", () => {
  const ds = errors(check(bench({ lensClock: { tick: 1 / 8 }, cameraClock: { frame: true } })().clock("none")));
  assert.deepEqual(ds.map((d) => [d.code, d.to.part]), [["S123", "lens"], ["S123", "camera"]]);
  assert.match(ds[0].message, /every 1\/8 s/);
  assert.match(ds[0].tip, /\.clock\("display"\)/);
  assert.match(ds[0].tip, /\{ demand: true \}/);
  const one = errors(check(bench({ cameraClock: { tick: 1 / 30 } })().clock("none")));
  assert.match(one[0].message, /part 'camera' \(camera\)/);
  assert.doesNotMatch(one[0].message, /'lens'/, "the demand part is not at fault");
  const ticking = bench({ lensClock: { tick: 1 / 8 }, cameraClock: { frame: true } });
  assert.deepEqual(errors(check(ticking())), []);
  assert.deepEqual(errors(check(ticking().clock("display"))), []);
});

test("S123 needs the parts' runtimes, as S116 does: without them the workbench builds and kit/run refuses the run", () => {
  const w = bench({ cameraClock: { tick: 1 / 30 }, runtimes: false })().clock("none");
  assert.deepEqual(errors(check(w)), []);
  assert.equal(clockOf(w), "none");
});

after(spokenInItsOwnWords);
