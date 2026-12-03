// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// A part's own Control beside a shared one: parts a written wire takes from `page.out.<control>` share it, and any
// other part that declares it plays its own, `page.out["<part>.<control>"]`. The parts are two source panes of one
// package (a text, a number, a toggle, a Control on a param) and a printer that declares none. Auto-wiring itself is
// auto-wire.test.js's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineUI, list } from "../../define/index.js";
import { tiny } from "../../run/test/helpers.js";
import { composedOf, page } from "../index.js";
import { check, codes, errors, workbench } from "./helpers.js";

const TEXT = "Event<{ value: str }>";
const NUMBER = "Event<{ value: f64 }>";
const FLAG = "Event<{ value: bool }>";
const of = (ds, code) => ds.filter((d) => d.code === code);

/** A source pane. `zoomMax` makes two packages' declarations of `zoom` differ. */
function pane(n = "pane", { zoomMax = 8, keys } = {}) {
  const t = tiny(n, {
    state: { got: list("f64", 100) }, inputs: false,
    ports: { in: { text: { seam: TEXT }, note: { seam: TEXT }, zoom: { seam: NUMBER }, wrap: { seam: FLAG } } },
  }, { clock: () => ({ demand: true }), init: () => ({ got: [] }), events: { in: { text: 8, note: 8, zoom: 8, wrap: 8 } }, step: (s) => s });
  defineUI(t.grammar, {
    views: { sheet: { element: `${n}-sheet`, module: "./sheet.js" } },
    controls: {
      text: { kind: "text", max: 40 },
      zoom: { kind: "number", min: 1, max: zoomMax, value: 1 },
      wrap: { kind: "toggle", value: false, ...(keys ? { keys } : {}) },
      tint: { kind: "number", min: 0, max: 1, value: 0, to: "param.tint" },
    },
  });
  return t.grammar;
}
/** A printer: a text input and no Controls. */
function printer() {
  const t = tiny("printer", { state: { n: "f64" }, inputs: false, ports: { in: { line: { seam: TEXT } }, out: {} } }, { clock: () => ({ demand: true }), init: () => ({ n: 0 }), events: { in: { line: 8 } }, step: (s) => s });
  return t.grammar;
}

function two(Q, options) {
  const P = pane("pane", options);
  const a = P("a").param("tint", { value: 0 }), b = (Q ?? P)("b").param("tint", { value: 0 }), c = printer()("c");
  const base = () => workbench("two").part(a).part(b).part(c).clock("none").show("controls");
  return { a, b, c, base };
}
const built = (w) => composedOf(w.build()).composed;
const controlsOf = (r) => r.parts.find((p) => p.name === "page").controls;
const wiresOf = (r, input = "") => r.wires.map((w) => `${w.from} ${w.to}`).filter((w) => w.includes(`.in.${input}`));

test("page.out[\"<part>.<control>\"] on a shared Control makes that part's copy a Control of its own, and the others share on", () => {
  const { a, b, base } = two();
  const w = base().wire(page.out.text, a.in.text).wire(page.out["b.text"], b.in.text);
  assert.deepEqual(errors(check(w)), []);
  const r = built(w);
  const controls = controlsOf(r);
  assert.deepEqual(Object.keys(controls).filter((k) => controls[k].decl.kind === "text"), ["text", "b.text"]);
  assert.deepEqual([controls.text.part, controls.text.control], [undefined, undefined]);
  assert.deepEqual([controls["b.text"].part, controls["b.text"].control, controls["b.text"].seam, controls["b.text"].decl], ["b", "text", TEXT, controls.text.decl]);
  assert.deepEqual(wiresOf(r, "text"), ["page.out.text a.in.text", "page.out.b.text b.in.text"]);
});

test("a Control wired into both parts is one for both, and each view reaches it; what is not written is each part's own", () => {
  const { a, b, base } = two();
  const r = built(base().wire(page.out.text, a.in.text).wire(page.out.text, b.in.text));
  assert.deepEqual(Object.keys(controlsOf(r)), ["text", "a.zoom", "a.wrap", "b.zoom", "b.wrap"]);
  assert.deepEqual([r.viewControls["a.view.sheet"].text, r.viewControls["b.view.sheet"].text], ["text", "text"]);
});

test("once a part has its own copy, page.out.<control> into it plays the copy, whatever order the wires are in", () => {
  const { a, b, base } = two();
  const w = base().wire(page.out.text, b.in.note).wire(page.out.text, a.in.text).wire(page.out["b.text"], b.in.text);
  assert.deepEqual(errors(check(w)), []);
  assert.deepEqual(wiresOf(built(w)).slice(0, 3), ["page.out.b.text b.in.note", "page.out.text a.in.text", "page.out.b.text b.in.text"]);
});

test("both spellings into one input are one input wired twice: S112", () => {
  const { a, b, base } = two();
  const ds = errors(check(base().wire(page.out.text, a.in.text).wire(page.out["b.text"], b.in.text).wire(page.out.text, b.in.text)));
  assert.deepEqual(codes(ds), ["S112"]);
  assert.match(ds[0].message, /b\.in\.text is already wired/);
});

test("a part's own Control that feeds another part plays its owner's input too, and the fed input has none of its own", () => {
  const { a, b, base } = two();
  const w = base().wire(page.out["a.text"], b.in.text);
  assert.deepEqual(check(w), []);
  const r = built(w);
  assert.deepEqual(wiresOf(r, "text"), ["page.out.a.text b.in.text", "page.out.a.text a.in.text"]);
  assert.equal(r.viewControls["a.view.sheet"].text, "a.text");
  assert.equal(r.viewControls["b.view.sheet"].text, null);
});

test("each view reaches its own part's copy, and a part still sharing reaches the shared one", () => {
  const { a, b, base } = two();
  const r = built(base().wire(page.out.zoom, a.in.zoom).wire(page.out["b.zoom"], b.in.zoom));
  assert.deepEqual([r.viewControls["a.view.sheet"].zoom, r.viewControls["b.view.sheet"].zoom], ["zoom", "b.zoom"]);
});

test("when every part that declares it takes its own copy, there is no shared Control, and page.out.<control> into another part is S111 listing the copies", () => {
  const { a, b, c, base } = two();
  const copies = () => base().wire(page.out["a.text"], a.in.text).wire(page.out["b.text"], b.in.text);
  assert.equal(Object.hasOwn(controlsOf(built(copies())), "text"), false);
  const [d] = of(check(copies().wire(page.out.text, c.in.line)), "S111");
  assert.match(d.message, /'a\.text' and 'b\.text'/);
  assert.match(d.message, /own copy/);
  assert.match(d.tip, /page\.out\["a\.text"\] or page\.out\["b\.text"\]/);
  assert.deepEqual(errors(check(copies().wire(page.out["a.text"], c.in.line))), []);
});

test("S111 for a part's copy of a Control the part does not declare names the part, what it declares, and who declares it", () => {
  const { a, b, c, base } = two();
  const [d] = of(check(base().wire(page.out.text, a.in.text).wire(page.out.text, b.in.text).wire(page.out["c.text"], c.in.line)), "S111");
  assert.match(d.message, /part 'c' \(printer\) declares no Control 'text'/);
  assert.match(d.message, /Its Controls: none/);
  assert.match(d.tip, /page\.out\.text/);
  assert.doesNotMatch(d.tip, /page\.out\["a\.text"\]/, "naming a's own would take a's share of the name");
  const [alone] = of(check(base().wire(page.out["c.text"], c.in.line)), "S111");
  assert.match(alone.tip, /page\.out\["a\.text"\]/);
});

test("S111 for a part-local Control named as a producer says it plays no input", () => {
  const { b, base } = two();
  const [d] = of(check(base().wire(page.out["a.tint"], b.in.zoom)), "S111");
  assert.match(d.message, /part 'a' \(pane\).*'tint'.*writes param\.tint.*no input/);
});

test("S111 for a name whose part is none of the workbench's stays the page's list", () => {
  const { a, base } = two();
  const [d] = of(check(base().wire(page.out["z.text"], a.in.text)), "S111");
  assert.match(d.message, /the page has no Control 'z\.text'/);
  assert.match(d.message, /Its Controls: a\.text, a\.zoom, a\.wrap, b\.text, b\.zoom, b\.wrap/, "as declared: what is on the page depends on the wires");
});

test("shared declarations that differ clash (S119) until one part's wire is deleted, which gives it its own", () => {
  const { a, b, base } = two(pane("wide", { zoomMax: 64 }));
  const [d] = of(check(base().wire(page.out.zoom, a.in.zoom).wire(page.out.zoom, b.in.zoom)), "S119");
  assert.match(d.tip, /delete the wire from page\.out\.zoom into b\.in\.zoom/);
  const w = base().wire(page.out.zoom, a.in.zoom);
  assert.deepEqual(errors(check(w)), []);
  const controls = controlsOf(built(w));
  assert.deepEqual([controls.zoom.decl.max, controls["b.zoom"].decl.max], [8, 64]);
});

test("a written own Control with keys binds the same codes as the shared one: S121, and the part handed to .part first takes them", () => {
  const x = two(undefined, { keys: ["KeyW"] });
  const later = check(x.base().wire(page.out.wrap, x.a.in.wrap).wire(page.out["b.wrap"], x.b.in.wrap));
  assert.deepEqual(codes(later), ["S121"], "neither wire is redundant: without it the Control would be automatic, S129");
  assert.match(later[0].message, /KeyW.*'wrap' and 'b\.wrap'.*'wrap', declared first, takes it/);
  assert.match(later[0].tip, /\.part/);
  const y = two(undefined, { keys: ["KeyW"] });
  const first = of(check(y.base().wire(page.out["a.wrap"], y.a.in.wrap).wire(page.out.wrap, y.b.in.wrap)), "S121");
  assert.match(first[0].message, /'a\.wrap' and 'wrap'.*'a\.wrap', declared first, takes it/);
});
