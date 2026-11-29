// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// The run's clock source, declared in the glue and carried by the composed record (the view contract draft, "Clocks";
// the workbench-as-a-Dialect spike, Rulings 1): `.clock("display")` or `.clock("none")`, display when the glue
// declares none. A clock that is not one is S122 (audio is designed and not built, and is refused by name); a clock
// "none" beside a part that must tick is S123. The serve-beyond case is a timeless glue of a lens and a camera, two
// packages with nothing to animate: neither a game nor a founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { compose, COMPOSE_CODES, CLOCKS, CLOCK_DEFAULT, ComposeError } from "../index.js";
import { tiny, ticker } from "../../run/test/helpers.js";

const D = { demand: true };
/** A lens (an output from its size) and a camera that reads it: both step on demand. */
function bench(lensClock = D, cameraClock = D) {
  const L = tiny("lens", { state: { f: "f64" }, inputs: false, ports: { out: { f: { seam: "f64", from: "f" } } } }, { clock: () => lensClock, init: (r) => ({ f: r.size ?? 50 }), step: (s) => s });
  const C = tiny("camera", { state: { f: "f64" }, ports: { in: { f: { seam: "f64", default: 0 } } } }, { clock: () => cameraClock, init: () => ({ f: 0 }), step: (s, c) => ({ f: c.inputs.f }) });
  const lens = L.grammar("lens").size(35), camera = C.grammar("camera");
  const runtimes = [L.runtime, C.runtime];
  return { lens, camera, runtimes, glue: () => compose("still").part(lens).part(camera).wire(lens.out.f, camera.in.f) };
}
const errors = (ds) => ds.filter((d) => d.severity === "error");

test("the clock sources are a typed constant set: display and none, and display is the default", () => {
  assert.deepEqual(CLOCKS, { display: "display", none: "none" });
  assert.ok(Object.isFrozen(CLOCKS));
  assert.equal(CLOCK_DEFAULT, CLOCKS.display);
});

test("a glue that declares no clock composes with clock display, as every glue before the verb did", () => {
  const b = bench();
  assert.equal(b.glue().build({ runtimes: b.runtimes }).clock, "display");
  assert.equal(b.glue().build().clock, "display", "with no runtimes too");
  const beat = ticker("beat", { tick: 1 / 4 });
  assert.equal(compose("mix").part(beat.part).build({ runtimes: [beat.runtime] }).clock, "display");
});

test("the Lens-plus-camera glue declares .clock(\"none\"): the record carries it, with no diagnostic", () => {
  const b = bench();
  const c = b.glue().clock("none");
  assert.deepEqual(c.check({ runtimes: b.runtimes }), []);
  assert.equal(c.build({ runtimes: b.runtimes }).clock, "none");
  assert.equal(b.glue().clock(CLOCKS.none).build().clock, "none", "the constant is the string");
});

test(".clock(\"display\") says the default out loud, beside ticking parts or demand ones", () => {
  const b = bench();
  assert.equal(b.glue().clock("display").build({ runtimes: b.runtimes }).clock, "display");
  const t = bench({ tick: 1 / 30 });
  assert.deepEqual(errors(t.glue().clock("display").check({ runtimes: t.runtimes })), []);
});

test("S122: a clock that is not one names the two that are", () => {
  const b = bench();
  for (const bad of ["frames", "", 60, null, undefined, { tick: 1 }, true]) {
    const ds = errors(b.glue().clock(bad).check({ runtimes: b.runtimes }));
    assert.deepEqual(ds.map((d) => d.code), ["S122"], JSON.stringify(bad));
    assert.match(ds[0].message, /"display"/);
    assert.match(ds[0].message, /"none"/);
    assert.match(ds[0].fix, /\.clock\("display"\)/);
    assert.equal(typeof ds[0].loc.start.line, "number");
  }
  assert.throws(() => b.glue().clock("frames").build(), ComposeError);
});

test("S122: audio is designed and not built, so it is refused by name, not offered", () => {
  const b = bench();
  const ds = errors(b.glue().clock("audio").check({ runtimes: b.runtimes }));
  assert.deepEqual(ds.map((d) => d.code), ["S122"]);
  assert.match(ds[0].message, /audio/);
  assert.match(ds[0].message, /not built/);
  assert.match(ds[0].fix, /\.clock\("display"\)/);
});

test("S122: a second .clock call; a composition has one clock source", () => {
  const b = bench();
  const ds = errors(b.glue().clock("none").clock("display").check({ runtimes: b.runtimes }));
  assert.deepEqual(ds.map((d) => d.code), ["S122"]);
  assert.match(ds[0].message, /one clock/);
  assert.match(ds[0].fix, /once/);
});

test("S123: clock none beside a part that must tick names the part, its clock and both fixes", () => {
  for (const [clock, said] of [[{ tick: 1 / 30 }, /every 1\/30 s/], [{ frame: true }, /display frame/]]) {
    const b = bench(D, clock);
    const ds = errors(b.glue().clock("none").check({ runtimes: b.runtimes }));
    assert.deepEqual(ds.map((d) => d.code), ["S123"], JSON.stringify(clock));
    assert.match(ds[0].message, /part 'camera' \(camera\)/);
    assert.match(ds[0].message, said);
    assert.doesNotMatch(ds[0].message, /'lens'/, "the demand part is not at fault");
    assert.match(ds[0].fix, /\.clock\("display"\)/);
    assert.match(ds[0].fix, /\{ demand: true \}/);
    assert.equal(ds[0].to.part, "camera");
    assert.throws(() => b.glue().clock("none").build({ runtimes: b.runtimes }), ComposeError);
  }
});

test("S123 names every part that must tick, one diagnostic each, and none when the glue declares display or nothing", () => {
  const b = bench({ tick: 1 / 8 }, { frame: true });
  assert.deepEqual(errors(b.glue().clock("none").check({ runtimes: b.runtimes })).map((d) => [d.code, d.to.part]), [["S123", "lens"], ["S123", "camera"]]);
  assert.deepEqual(errors(b.glue().check({ runtimes: b.runtimes })), []);
  assert.deepEqual(errors(b.glue().clock("display").check({ runtimes: b.runtimes })), []);
});

test("S123 needs the parts' runtimes, as S116 does: without them the glue builds and kit/run refuses the run", () => {
  const b = bench(D, { tick: 1 / 30 });
  assert.deepEqual(errors(b.glue().clock("none").check()), []);
  assert.equal(b.glue().clock("none").build().clock, "none");
});

test("the two codes are in the table", () => {
  assert.ok(Object.hasOwn(COMPOSE_CODES, "S122") && Object.hasOwn(COMPOSE_CODES, "S123"));
});
