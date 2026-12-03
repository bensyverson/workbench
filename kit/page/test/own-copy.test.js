// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// A part's own copy of a shared Control on the page: two mixer strips from different packages whose `level` knobs
// differ and whose `mute` toggles have a key. The first strip takes its own copy.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createPage } from "../index.js";
import { defineUI } from "../../define/index.js";
import { workbench, page, composedOf } from "../../workbench/index.js";
import { tiny } from "../../run/test/helpers.js";
import { frames } from "../fixtures/bench.js";

function strip(n, max, label) {
  const t = tiny(n, {
    state: { level: "f64", mute: "bool" }, inputs: false,
    ports: { in: { level: { seam: "Event<{ value: f64 }>" }, mute: { seam: "Event<{ value: bool }>" } }, out: {} },
  }, {
    clock: () => ({ tick: 1 / 30 }), events: { in: { level: 8, mute: 8 } }, init: () => ({ level: 0, mute: false }),
    step: (s, c) => ({ level: c.inputs.level.reduce((_, r) => r.value, s.level), mute: c.inputs.mute.reduce((_, r) => r.value, s.mute) }),
  });
  const ui = defineUI(t.grammar, { controls: {
    level: { kind: "number", min: 0, max, value: 0, label },
    mute: { kind: "toggle", value: false, keys: ["KeyM"] },
  } });
  return { G: t.grammar, ui, rt: t.runtime };
}

function desk() {
  const a = strip("lead", 4, "Lead"), b = strip("bus", 100, "Bus");
  const x = a.G("x"), y = b.G("y");
  const w = workbench("desk").part(x).part(y)
    .wire(page.out["x.level"], x.in.level).wire(page.out["x.mute"], x.in.mute)
    .wire(page.out.level, y.in.level).wire(page.out.mute, y.in.mute)
    .show("controls");
  const { composed } = composedOf(w.build());
  const f = frames();
  const pg = createPage({ composed, runtimes: [a.rt, b.rt], packages: [{ name: "lead", ui: a.ui }, { name: "bus", ui: b.ui }], requestFrame: f.requestFrame });
  pg.start(); pg.unlock(); f.tick(0); f.tick(16);
  let ms = 100;
  const run = () => { f.tick(ms); f.tick(ms + 200); ms += 400; };
  return { pg, run, level: (p) => pg.run.state(p).level, mute: (p) => pg.run.state(p).mute };
}

test("the shared Control is the sharing part's, with that part's declaration, when the first declarer has its own copy", () => {
  const { pg } = desk();
  const by = Object.fromEntries(pg.controls().map((c) => [c.name, c]));
  assert.deepEqual([by.level.part, by.level.decl.max, by.level.decl.label], ["y", 100, "Bus"]);
  assert.deepEqual([by["x.level"].part, by["x.level"].control, by["x.level"].decl.max], ["x", "level", 4]);
});

test("each plays its own part, and is held to its own range", () => {
  const d = desk();
  d.pg.control("level", { value: 50 });
  d.pg.control("x.level", { value: 3 });
  assert.throws(() => d.pg.control("x.level", { value: 50 }), /above the maximum 4/);
  d.run();
  assert.deepEqual([d.level("x"), d.level("y")], [3, 50]);
});

test("a key two copies declare plays the one declared first, the copy of the part handed to .part first", () => {
  const d = desk();
  d.pg.key({ code: "KeyM", type: "keydown" });
  d.pg.key({ code: "KeyM", type: "keyup" });
  d.run();
  assert.deepEqual([d.mute("x"), d.mute("y")], [true, false]);
});

test("a shared Control is never described by another part's Control of the name that is its own (with `to`, or part-local)", () => {
  const knob = (n, more, local = false) => {
    const ins = local ? {} : { level: { seam: "Event<{ value: f64 }>" } };
    const t = tiny(n, { state: { level: "f64" }, inputs: false, ports: { in: ins, out: {} } },
      { clock: () => ({ tick: 1 / 30 }), events: { in: local ? {} : { level: 8 } }, init: () => ({ level: 0 }), step: (s) => s });
    const ui = defineUI(t.grammar, { controls: { level: { kind: "number", min: 0, max: 9, value: 0, ...more } } });
    return { G: t.grammar, rt: t.runtime, pkg: { name: n, ui } };
  };
  const all = [knob("written", { max: 2, to: "param.level" }), knob("loose", { max: 3, to: "param.level" }, true), knob("plain", {})];
  const [x, y, z] = [all[0].G("x").param("level", { value: 0 }), all[1].G("y").param("level", { value: 0 }), all[2].G("z")];
  for (const wired of [true, false]) {
    let w = workbench("t").part(x).part(y).part(z).wire(page.out.level, z.in.level);
    if (wired) w = w.wire(page.out.level, x.in.level);
    const { composed } = composedOf(w.show("controls").build());
    const pg = createPage({ composed, runtimes: all.map((k) => k.rt), packages: all.map((k) => k.pkg), requestFrame: frames().requestFrame });
    const c = pg.controls().find((k) => k.name === "level");
    assert.deepEqual([c.part, c.to, c.decl.max], ["z", undefined, 9], wired ? "x's own is wired" : "x's own is not wired");
  }
});
