// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// The composed record of a workbench is kit/compose's for the same composition, lines aside: kit/compose's living
// compositions, each written both ways (both.js). Goes with kit/compose when that retires.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineRuntime, list } from "../../define/index.js";
import { maze, particles } from "../../define/fixtures/seams-dialects.js";
import { bell, board, sender, layout, typeface } from "../../define/fixtures/families.js";
import { tiny } from "../../run/test/helpers.js";
import { both, stack, defineUI } from "./both.js";

const GRID = ["##########", "#..c...c.#", "#.##.###.#", "#c.....c.#", "#.###.##.#", "#...c....#", "#.#.###c.#", "##########"];
const level = (g) => g("level").grid(GRID).control("(pl, pad) => { pl.dx = pad.left ? -1 : 0; }");
const fx = (g) => g("fx").bounds({ width: 320, height: 320 }).emitter("pop", { x: 160, y: 160, trigger: "burst" }).rate("(t, live) => 0").spawn("(p, rng) => { if (ev == null) return; p.pos = ev.at; p.life = inp.radius; }");

const coins = () => {
  const m = maze(), p = particles();
  const l = level(m), f = fx(p);
  return { parts: [l, f], l, f, versions: [[m, "0.2.0"], [p, "0.3.0"]] };
};

test("coin-bursts: a fit edge, an Event wire converted along it, versions and a shown part", () => {
  const r = both("coin-bursts", coins, (c, { l, f }, way) => way.edge(c, l.frame.cell, f.frame.px, "fit").wire(l.out.picked, f.in.burst).show(f));
  assert.deepEqual(r.composed.wires[0].convert[0].scale, [32, 32]);
  assert.equal(r.composed.parts[0].version, "0.2.0");
});

test("coin-bursts with an edge written out, and the other part shown", () => {
  both("x", coins, (c, { l, f }, way) => way.edge(c, l.frame.cell, f.frame.px, { scale: 32, offset: [16, 48] }).wire(l.out.picked, f.in.burst).show(l));
});

test("an anchored edge", () => {
  both("x", coins, (c, { l, f }, way) => way.edge(c, l.frame.cell, f.frame.px, { scale: [2, 2], anchor: { from: ["center", "min"], to: "max" }, offset: [0, 4] }).wire(l.out.picked, f.in.burst).show(f));
});

const demand = () => ({ demand: true });
const still = (grammar, events) => defineRuntime(grammar, { clock: demand, init: () => ({ t: 0, level: 0 }), step: (s) => s, events });
const routed = () => {
  const bells = bell(), boards = board(), senders = sender();
  const low = bells("low"), feet = boards("feet").pedal("up", { travel: 1 });
  const r = senders("r").instrument(low).instrument(feet).route("one", low.in.ring).route("two", feet.in.stomp.up);
  const spare = bells("spare");
  return { parts: [r, low, feet, spare], r, low, feet, spare, runtimes: [still(senders, { out: { send: 3 } }), still(bells, { out: { rang: 1 }, in: { ring: 8 } }), still(boards, { in: { stomp: 8, reset: 1 } })] };
};

test("a router with two instruments: .wireEach with a delayed member's options, a written member and a left one", () => {
  both("w", routed, (c, { r, feet }) => c.wireEach(r.out.send, { delay: true, overflow: "keepLast" }).wire(r.out.send.feet.stomp.up, feet.in.stomp.up).show(r));
  both("w", routed, (c, { r, spare }) => c.wire(r.out.send.low.ring, spare.in.ring).leave(r.out.send.feet.stomp.up).show(r));
  both("w", routed, (c, { r }) => c.wireEach(r.out.send, { overflow: "keepFirst" }).show(r));
});

test("a router with a member nothing covers: a warning, and the same record", () => {
  const r = both("w", routed, (c, { r, low }) => c.wire(r.out.send.low.ring, low.in.ring).show(r));
  assert.deepEqual(r.warnings, ["S126"]);
});

test("a layout with two typefaces, wired member by member, under .clock(\"none\")", () => {
  const faces = () => {
    const types = typeface(), pages = layout();
    const serif = types("serif"), mono = types("mono").xheight(7);
    return { parts: [serif, mono, pages("sheet").face(serif).face(mono)], serif, mono };
  };
  const r = both("book", faces, (c, { serif, mono, parts }) => c.wire(serif.out.height, parts[2].in.height.serif).wire(mono.out.height, parts[2].in.height.mono).wire(mono.out.glyph, parts[2].in.glyphs.mono).clock("none").show(parts[2]));
  assert.equal(r.composed.clock, "none");
  assert.equal(r.composed.wires.length, 3);
});

test("a param wire, a rename and a wire constant", () => {
  const made = () => {
    const quiet = { clock: () => ({ demand: true }), init: () => ({ n: 0 }), step: (s) => s };
    const src = tiny("src", { state: { n: "f64" }, inputs: false, ports: { in: {}, out: { level: { seam: "f64", from: "n" }, hit: { seam: "Event<{ n: f64 }>" } } } }, { ...quiet, events: { out: { hit: 1 } } });
    const sink = tiny("sink", { state: { n: "f64" }, inputs: false, ports: { in: { got: { seam: "Event<{ amount: f64, kind: str, extra: f64 = 2 }>" } }, out: {} } }, { ...quiet, events: { in: { got: 8 } } });
    return { parts: [src.grammar("a"), sink.grammar("b").param("gain", { value: 1 })] };
  };
  const r = both("p", made, (c, { parts: [a, b] }) => c.wire(a.out.level, b.param.gain).wire(a.out.hit, b.in.got, { rename: { n: "amount" }, set: { kind: "coin" } }).show(b));
  assert.equal(r.composed.wires[1].set.kind, "coin");
});

/** The voice package of compose's view-controls test: a shared `depth`, a keyed `ratio`, a part-local `cutoff`, two views. */
function voices() {
  const NUMBER = "Event<{ value: f64 }>";
  const t = tiny("voice", {
    state: { got: list("f64", 100) }, inputs: false,
    ports: { in: { depth: { seam: NUMBER }, tag: { seam: "Event<{ value: str }>" }, ratio: { seam: "Event<{ key: str, value: f64 }>" } }, out: {} },
  }, { clock: () => ({ tick: 1 / 30 }), init: () => ({ got: [] }), events: { in: { depth: 8, tag: 8, ratio: 8 } }, step: (s) => s });
  const ui = defineUI(t.grammar, {
    views: { face: { element: "voice-face", module: "./face.js" }, scope: { element: "voice-scope", module: "./scope.js" } },
    controls: {
      depth: { kind: "number", min: 0, max: 10, value: 0 },
      tag: { kind: "text", max: 4 },
      ratio: { kind: "number", min: 0.25, max: 16, value: 1, each: () => [{ key: "a" }, { key: "b" }] },
      cutoff: { kind: "number", min: 20, max: 2000, value: 440, to: "param.cutoff" },
    },
  });
  const a = t.grammar("a").param("cutoff", { value: 440 }), b = t.grammar("b").param("cutoff", { value: 880 });
  return { parts: [a, b], a, b, uis: [ui], runtimes: [t.runtime] };
}

test("two voices of one package: the page, its Controls (shared and each part's own), viewControls and a part's tabs", () => {
  const r = both("duo", voices, (c, { a, b }, way) => c.wire(way.page.out.depth, a.in.depth).wire(way.page.out.ratio, a.in.ratio).wire(way.page.out.ratio, b.in.ratio).show(a));
  assert.equal(r.composed.parts[0].dialect, "page");
  assert.equal(r.composed.viewControls["a.view.face"].ratio, "a.ratio");
  assert.equal(r.composed.layout.kind, "tabs");
  both("duo", voices, (c, { a, b }, way) => c.wire(way.page.out["b.ratio"], a.in.ratio).show(a.view.scope));
});

test("a part whose UI stacks its own views: the stack's placement comes from the part's own edges", () => {
  const made = () => {
    const box = () => ({ min: [0, 0], max: [64, 32] });
    const t = tiny("chart", {
      state: { n: "f64" }, inputs: false, ports: { in: {}, out: {} },
      frames: { px: { dims: 2, note: "p", extent: box }, mark: { dims: 2, note: "m", extent: () => ({ min: [0, 0], max: [8, 8] }) } },
      edges: () => [{ from: "mark", to: "px", scale: 2, offset: [4, 4] }],
    }, { clock: () => ({ demand: true }), init: () => ({ n: 0 }), step: (s) => s });
    const ui = defineUI(t.grammar, { views: { plot: { element: "chart-plot", module: "./plot.js", frame: "px" }, cursor: { element: "chart-cursor", module: "./cursor.js", frame: "mark" } }, layout: stack("plot", "cursor") });
    return { parts: [t.grammar("c")], uis: [ui] };
  };
  const r = both("chart", made, (c, { parts: [p] }) => c.show(p));
  assert.equal(r.composed.layout.kind, "stack");
  assert.equal(r.composed.layout.items[1].from, "c.mark");
});
