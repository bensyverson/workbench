// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// Review probes of 907449e (leaf gZxU8R), by rev-cut3: the commit removed a branch of analyze.js that sat between the
// seam comparison and the frame-path planning (a picture on a wire). A sequencer wired into a page-layout part,
// neither a founding example, with ports and a frame whose names merely contain the retired words: every tagged kind
// (a point, a vector, a rate, a quantity) still plans or is refused by its own code, S251 to S256. Green on the first
// run: these pin what a differential against the parent commit found unchanged (20 glues, checked, built and run).
import { test } from "node:test";
import assert from "node:assert/strict";
import { compose } from "../index.js";
import { defineDialect, defineGrammar, defineRuntime, exact, list, struct, vector, name, data } from "../../define/index.js";
import { createRun } from "../../run/index.js";

const base = (n) => ({
  name: n, numberType: "f64", types: { v2: vector(2, "f64") }, spaces: { s: { pure: true } },
  objects: { Params: { label: "the params ($)", members: {} }, In: { label: "the inputs (inp)", members: {} } },
  globals: { $: "Params", inp: "In" }, targets: { js: { accepts: "*", compare: exact() } },
  slots: { v: { params: [], returns: "f64", space: "s" } }, params: { object: "Params", name: "$" }, text: () => "",
});
function kits() {
  const S = defineGrammar(defineDialect({
    ...base("seq"),
    state: { t: "f64", playhead: "f64", cursor: "v2", drawn: "f64", notes: list(struct({ at: "v2", len: "f64" }), 64) },
    frames: {
      roll: { dims: 2, note: "beats by pitches", extent: () => ({ min: [0, 0], max: [8, 12] }) },
      beat: { dims: 1, note: "beats from the start" },
      Draw: { dims: 2, note: "a frame merely named Draw, with no extent" },
    },
    edges: () => [{ from: "roll", to: "Draw", scale: 8, offset: 4 }],
    ports: { out: {
      hit: { seam: "Event<{ at: point2@roll, draw: bool }>", note: "a note that started" },
      draw: { seam: "point2@roll", from: (s) => [s.playhead, s.cursor.y], note: "the cell under the playhead; a port merely named draw" },
      cursor: { seam: "point2@Draw", from: "cursor", note: "the cursor in the frame named Draw" },
      swing: { seam: "vec2@roll", from: "cursor", note: "a displacement on the roll" },
      scroll: { seam: "vec2@roll/s", from: "cursor", note: "a scroll speed" },
      reach: { seam: "f64@roll", from: "drawn", note: "a length on the roll" },
      span: { seam: "f64@beat", from: "drawn", note: "the pattern's length" },
      image: { seam: "f64", from: "drawn", note: "a count; a port merely named image" },
      notes: { seam: "list<{ at: point2@roll, len: f64@roll }, 64>", from: "notes", note: "every note" },
    } },
  }), { root: "pattern", constructs: { pattern: { opens: [name()], slots: { steps: { kind: "decl", args: [data("number")], once: true } } } } });
  const L = defineGrammar(defineDialect({
    ...base("layout"),
    state: { t: "f64", page: struct({ width: "f64", height: "f64" }), stage: "f64", pointer: "f64" },
    frames: { pt: { dims: 2, note: "points on the page", extent: (record) => ({ min: [0, 0], max: [record.page.width, record.page.height] }) } },
    ports: { in: {
      glyph: { seam: "Event<{ at: point2@pt, advance: f64@pt = 12, draw: bool = true }>", note: "a glyph outline arriving from a typeface package" },
      pointer: { seam: "point2@pt", default: [0, 0], note: "a value input merely named pointer" },
      nudge: { seam: "vec2@pt", default: [0, 0], note: "a displacement" },
      drift: { seam: "vec2@pt/s", default: [0, 0], note: "a scroll speed" },
      gutter: { seam: "f64@pt", default: 18, note: "the gutter" },
      image: { seam: "list<{ at: point2@pt, len: f64@pt }, 64>", default: [], note: "placed boxes; a port merely named image" },
    } },
    inputs: { object: "In", name: "inp" },
  }), { root: "doc", constructs: { doc: { opens: [name()], slots: { page: { kind: "decl", args: [data({ width: "number", height: "number" })], once: true, required: true } } } } });
  const runtimes = [
    defineRuntime(S, { clock: () => ({ tick: 1 / 8 }), init: () => ({ t: 0, playhead: 0, cursor: [1, 2], drawn: 3, notes: [{ at: [2, 3], len: 2 }] }), step: (s, ctx) => { ctx.events.hit.push({ at: [1, 3], draw: false }); return { ...s, t: s.t + ctx.dt, playhead: s.playhead + 1 }; }, events: { out: { hit: 8 } } }),
    defineRuntime(L, { clock: () => ({ tick: 1 / 8 }), init: (r) => ({ t: 0, page: r.page, stage: 0, pointer: 0 }), step: (s, ctx) => ({ ...s, t: s.t + ctx.dt, stage: ctx.inputs.glyph.reduce((a, g) => a + g.at[0] + g.advance, 0) + ctx.inputs.gutter + ctx.inputs.nudge[0] + ctx.inputs.drift[1] + (ctx.inputs.image[0]?.len ?? 0), pointer: ctx.inputs.pointer[0] + 1000 * ctx.inputs.pointer[1] }), events: { in: { glyph: 8 } } }),
  ];
  return { p: S("p").steps(8), d: L("d").page({ width: 612, height: 792 }), runtimes };
}
/** The error codes of a glue over the two parts. @param {(c: any, k: any) => any} glue */
function codes(glue) {
  const k = kits();
  return glue(compose("print-shop").part(k.p).part(k.d), k).show(k.d).check({ runtimes: k.runtimes }).filter((x) => x.severity === "error").map((x) => x.code);
}
const joined = (c, k, edge = { scale: 10, offset: 5 }) => c.frame(k.p.frame.roll, k.d.frame.pt, edge);

test("every tagged kind plans across a frame path, a Dialect's own edge included, and a run converts each as its kind", () => {
  const k = kits();
  const { p, d } = k;
  const built = joined(compose("print-shop").part(p).part(d), k)
    .wire(p.out.hit, d.in.glyph).wire(p.out.cursor, d.in.pointer).wire(p.out.swing, d.in.nudge).wire(p.out.scroll, d.in.drift).wire(p.out.reach, d.in.gutter).wire(p.out.notes, d.in.image)
    .show(d).build({ runtimes: k.runtimes });
  assert.deepEqual(built.wires.map((w) => [w.from.split(".").at(-1), w.convert.map((c) => `${c.field}:${c.kind}${c.rate ? "/s" : ""}`).join(" ")]), [
    ["hit", "at:point"], ["cursor", ":point"], ["swing", ":vector"], ["scroll", ":vector/s"], ["reach", ":quantity"], ["notes", "[].at:point [].len:quantity"],
  ]);
  assert.deepEqual(Object.keys(built), ["name", "clock", "viewControls", "parts", "wires", "frames", "show"]);
  const run = createRun(built, { runtimes: k.runtimes }).runUntil(0.25);
  assert.deepEqual(run.diagnostics.filter((x) => x.severity === "error"), []);
  // cursor [1, 2] is in Draw: back through the Dialect's edge (÷8, −4) to roll, then ×10 +5 to pt
  assert.equal(run.state("d").pointer, ((1 - 4) / 8 * 10 + 5) + 1000 * ((2 - 4) / 8 * 10 + 5));
  // one glyph at roll x 1 (×10 +5 = 15) with the advance filled (12); gutter 3 × 10; nudge 1 × 10; drift 2 × 10; a note's len 2 × 10
  assert.equal(run.state("d").stage, 15 + 12 + 30 + 10 + 20 + 20);
});

test("S251 to S256 are each refused as before, for a point, a vector, a rate and a quantity", () => {
  const all = (c, k) => c.wire(k.p.out.draw, k.d.in.pointer).wire(k.p.out.swing, k.d.in.nudge).wire(k.p.out.scroll, k.d.in.drift).wire(k.p.out.reach, k.d.in.gutter);
  assert.deepEqual(codes((c, k) => all(joined(c, k), k)), []);
  assert.deepEqual(codes(all), ["S251", "S251", "S251", "S251"], "no frame path, each kind");
  assert.deepEqual(codes((c, k) => joined(c, k).wire(k.p.out.span, k.d.in.gutter)), ["S251"], "frames of different dims");
  assert.deepEqual(codes((c, k) => joined(c, k).wire(k.p.out.image, k.d.in.gutter)), ["S252"], "tagged on one side only");
  assert.deepEqual(codes((c, k) => joined(c, k).frame(k.p.frame.Draw, k.d.frame.pt, { scale: 3 }).wire(k.p.out.cursor, k.d.in.pointer)), ["S253"], "the glue's edge and the Dialect's disagree");
  assert.deepEqual(codes((c, k) => all(joined(c, k, { scale: [10, 20] }), k)), ["S254"], "only the quantity minds a non-uniform scale");
  assert.deepEqual(codes((c, k) => joined(c, k).wire(k.p.out.draw, k.d.in.nudge)), ["S255"], "a point into a vector");
  assert.deepEqual(codes((c, k) => joined(c, k).wire(k.p.out.swing, k.d.in.pointer)), ["S255"], "a vector into a point");
  assert.deepEqual(codes((c, k) => c.frame(k.p.frame.Draw, k.d.frame.pt, "fit").wire(k.p.out.cursor, k.d.in.pointer)), ["S256"], "fit with a frame that has no extent");
  assert.deepEqual(codes((c, k) => joined(c, k, "fit").wire(k.p.out.draw, k.d.in.pointer)), []);
  assert.deepEqual(codes((c, k) => joined(c, k).wire(k.p.out.scroll, k.d.in.nudge)), ["S201"], "a rate into a vector");
  assert.deepEqual(codes((c, k) => joined(c, k).wire(k.p.out.image, k.d.in.image)), ["S201"], "ports merely named image are judged by their seams");
});
