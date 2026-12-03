// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// Auto-wired page Controls (project/2026-12-03-auto-wiring-draft.md): a Control no written wire feeds is played from
// the page by its part's own Control. The parts are an optics bench's two panes of one package (a text, a number, a
// keyed toggle and a Control on a param), a package with a different zoom, and a printer with no UI.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { defineRuntime, defineUI, list, run } from "../../define/index.js";
import { tiny } from "../../run/test/helpers.js";
import { bell, sender } from "../../define/fixtures/families.js";
import { composedOf, page, presetOf, WORKBENCH_CODES } from "../index.js";
import { check, codes, errors, spokenInItsOwnWords, workbench } from "./helpers.js";

const TEXT = "Event<{ value: str }>";
const NUMBER = "Event<{ value: f64 }>";
const FLAG = "Event<{ value: bool }>";
const of = (ds, code) => ds.filter((d) => d.code === code);

/** A pane with these Controls; `events` are its per-step maxes. */
function pane(n = "pane", { controls, events = { text: 8, zoom: 8, wrap: 8, other: 8 }, clock = () => ({ demand: true }) } = {}) {
  const t = tiny(n, {
    state: { got: list("f64", 100) }, inputs: false,
    ports: { in: { text: { seam: TEXT }, zoom: { seam: NUMBER }, wrap: { seam: FLAG }, other: { seam: TEXT } }, out: { said: { seam: TEXT } } },
  }, { clock, init: () => ({ got: [] }), events: { in: events, out: { said: 1 } }, step: (s) => s });
  defineUI(t.grammar, {
    views: { sheet: { element: `${n}-sheet`, module: "./sheet.js" } },
    controls: controls ?? {
      text: { kind: "text", max: 40 },
      zoom: { kind: "number", min: 1, max: 8, value: 1 },
      wrap: { kind: "toggle", value: false, keys: ["KeyW"] },
      tint: { kind: "number", min: 0, max: 1, value: 0, to: "param.tint" },
    },
  });
  return t.grammar;
}
const plain = () => ({ text: { kind: "text", max: 40 }, zoom: { kind: "number", min: 1, max: 8, value: 1 } });
const printer = () => tiny("printer", { state: { n: "f64" }, inputs: false, ports: { in: { line: { seam: TEXT } }, out: { line: { seam: TEXT } } } }, { clock: () => ({ demand: true }), init: () => ({ n: 0 }), events: { in: { line: 8 }, out: { line: 1 } }, step: (s) => s }).grammar;

const built = (w) => composedOf(w.build()).composed;
const pageOf = (r) => r.parts.find((p) => p.name === "page");
const controlNames = (r) => Object.keys(pageOf(r)?.controls ?? {});
const wiresOf = (r) => r.wires.map((w) => `${w.from} ${w.to}`);
const P = (G, n) => G(n).param("tint", { value: 0 });
const bench = (...parts) => parts.reduce((w, p) => w.part(p), workbench("bench")).clock("none").show("controls");

// ---- rule 1 ----

test("an unfed Control input is played from the page by its part's own Control, with no wire written", () => {
  const a = P(pane("pane", { controls: plain() }), "a");
  const w = bench(a);
  assert.deepEqual(check(w), []);
  const r = built(w);
  assert.deepEqual(controlNames(r), ["a.text", "a.zoom"]);
  assert.deepEqual([pageOf(r).controls["a.zoom"].part, pageOf(r).controls["a.zoom"].control, pageOf(r).controls["a.zoom"].decl.max], ["a", "zoom", 8]);
  assert.deepEqual(wiresOf(r), ["page.out.a.text a.in.text", "page.out.a.zoom a.in.zoom"]);
  assert.deepEqual([r.viewControls["a.view.sheet"].text, r.viewControls["a.view.sheet"].zoom], ["a.text", "a.zoom"]);
});

test("two parts declaring one name each play their own, even where the declarations differ", () => {
  const wide = plain();
  wide.zoom.max = 64;
  const a = pane("pane", { controls: plain() })("a"), b = pane("wide", { controls: wide })("b");
  const w = bench(a, b);
  assert.deepEqual(check(w), []);
  const r = built(w);
  assert.deepEqual(controlNames(r), ["a.text", "a.zoom", "b.text", "b.zoom"]);
  assert.deepEqual([pageOf(r).controls["a.zoom"].decl.max, pageOf(r).controls["b.zoom"].decl.max], [8, 64]);
});

test("written wires come first in the composed record, then the automatic ones in the order of the parts", () => {
  const G = pane("pane", { controls: plain() }), a = G("a"), b = G("b"), c = printer()("c");
  const r = built(bench(a, b, c).wire(c.out.line, b.in.other));
  assert.deepEqual(wiresOf(r), ["c.out.line b.in.other", "page.out.a.text a.in.text", "page.out.a.zoom a.in.zoom", "page.out.b.text b.in.text", "page.out.b.zoom b.in.zoom"]);
});

// ---- rules 2 and 3 ----

test("a Control is shared by writing it into each part, and a part that writes nothing keeps its own", () => {
  const G = pane("pane", { controls: plain() }), a = G("a"), b = G("b"), c = G("c");
  const w = bench(a, b, c).wire(page.out.zoom, a.in.zoom).wire(page.out.zoom, b.in.zoom);
  assert.deepEqual(check(w), []);
  const r = built(w);
  assert.deepEqual(controlNames(r), ["a.text", "zoom", "b.text", "c.text", "c.zoom"]);
  assert.deepEqual([r.viewControls["a.view.sheet"].zoom, r.viewControls["c.view.sheet"].zoom], ["zoom", "c.zoom"]);
});

test("S119 judges only the parts that share: a differing declaration that is not written shared is the part's own", () => {
  const wide = plain();
  wide.zoom.max = 64;
  const G = pane("pane", { controls: plain() }), H = pane("wide", { controls: wide });
  const a = G("a"), b = G("b"), c = H("c");
  assert.deepEqual(check(bench(a, b, c).wire(page.out.zoom, a.in.zoom).wire(page.out.zoom, b.in.zoom)), []);
  const [d] = of(check(bench(a, c).wire(page.out.zoom, a.in.zoom).wire(page.out.zoom, c.in.zoom)), "S119");
  assert.match(d.message, /part 'a' \(pane\)/);
  assert.match(d.tip, /delete .*c\.in\.zoom/);
});

test("a written wire from another part replaces the automatic one: the input has no Control", () => {
  const G = pane("pane", { controls: plain() }), a = G("a"), c = printer()("c");
  const w = bench(a, c).wire(c.out.line, a.in.text);
  assert.deepEqual(check(w), []);
  const r = built(w);
  assert.deepEqual(controlNames(r), ["a.zoom"]);
  assert.equal(r.viewControls["a.view.sheet"].text, null);
});

test("feeding one part's own Control into another: the owner is still auto-wired, the fed part is not", () => {
  const G = pane("pane", { controls: plain() }), a = G("a"), b = G("b");
  const w = bench(a, b).wire(page.out["a.text"], b.in.text);
  assert.deepEqual(check(w), []);
  const r = built(w);
  assert.deepEqual(wiresOf(r).filter((x) => x.includes("a.text")), ["page.out.a.text b.in.text", "page.out.a.text a.in.text"]);
  assert.equal(controlNames(r).includes("b.text"), false);
  assert.equal(r.viewControls["b.view.sheet"].text, null);
});

test("a .wireEach member that feeds a Control input replaces its automatic wire", () => {
  const Bell = bell();
  defineRuntime(Bell, { clock: () => ({ demand: true }), init: () => ({ t: 0, level: 0 }), step: (s) => s, events: { in: { ring: 4 }, out: { rang: 1 } } });
  defineUI(Bell, { controls: { ring: { kind: "record" } } });
  const low = Bell("low"), r = sender()("r").instrument(low).route("one", low.in.ring);
  const base = () => workbench("w").part(r).part(low).clock("none").show("controls");
  const wired = base().wireEach(r.out.send);
  assert.deepEqual(errors(check(wired)), []);
  assert.deepEqual(wiresOf(built(wired)), ["r.out.send.low.ring low.in.ring"]);
  assert.deepEqual(wiresOf(built(base().leave(r.out.send.low.ring))), ["page.out.low.ring low.in.ring"]);
});

test("page.out.<control> into a part with no such Control, where no part shares the name, is S111 listing each part's own", () => {
  const G = pane("pane", { controls: plain() }), a = G("a"), b = G("b"), c = printer()("c");
  const [d] = of(check(bench(a, b, c).wire(page.out.text, c.in.line)), "S111");
  assert.match(d.tip, /page\.out\["a\.text"\] or page\.out\["b\.text"\]/);
  assert.deepEqual(errors(check(bench(a, b, c).wire(page.out["a.text"], c.in.line))), []);
  // shared by a part, the bare name feeds another part too
  assert.deepEqual(errors(check(bench(a, b, c).wire(page.out.text, a.in.text).wire(page.out.text, c.in.line))), []);
});

test("page.out.<control> where every input of that name is fed from elsewhere is S111 naming the part's own", () => {
  const G = pane("pane", { controls: plain() }), a = G("a"), s = printer()("s"), c = printer()("c");
  const [d] = of(check(bench(a, s, c).wire(s.out.line, a.in.text).wire(page.out.text, c.in.line)), "S111");
  assert.match(d.tip, /page\.out\["a\.text"\]/);
});

// ---- rule 4: hide ----

test(".hide gives an input no Control and no wire, and its view reaches none", () => {
  const a = P(pane(), "a");
  const w = bench(a).hide(a.in.wrap);
  assert.deepEqual(check(w), []);
  const r = built(w);
  assert.deepEqual(controlNames(r), ["a.text", "a.zoom"]);
  assert.equal(wiresOf(r).some((x) => x.includes("wrap")), false);
  assert.equal(r.viewControls["a.view.sheet"].wrap, null);
});

test(".hide frees the key: two parts on one code are fine when one is hidden", () => {
  const G = pane(), a = P(G, "a"), b = P(G, "b");
  assert.deepEqual(check(bench(a, b).hide(b.in.wrap)), []);
});

test("S102 for hiding an input wired from the page, whatever the order", () => {
  const a = P(pane(), "a");
  for (const w of [bench(a).wire(page.out.zoom, a.in.zoom).hide(a.in.zoom), bench(a).hide(a.in.zoom).wire(page.out["a.zoom"], a.in.zoom)]) {
    const [d] = errors(check(w));
    assert.equal(d.code, "S102");
    assert.match(d.message, /a\.in\.zoom/);
    assert.match(d.tip, /remove/);
  }
});

test("S102 for hiding an input no Control plays, naming the Controls there are, and for hiding one twice", () => {
  const a = P(pane(), "a");
  const [d] = errors(check(bench(a).hide(a.in.other)));
  assert.equal(d.code, "S102");
  assert.match(d.message, /no Control/);
  assert.match(d.tip, /a\.in\.text/);
  const [twice] = errors(check(bench(a).hide(a.in.zoom).hide(a.in.zoom)));
  assert.equal(twice.code, "S102");
  assert.match(twice.message, /twice/);
});

test("hiding an input another part feeds is allowed: it had no Control already", () => {
  const a = P(pane(), "a"), c = printer()("c");
  assert.deepEqual(check(bench(a, c).wire(c.out.line, a.in.text).hide(a.in.text)), []);
});

test(".hide of a stray or unknown name is the builder's own diagnostic alone", () => {
  const a = P(pane(), "a"), c = printer()("c");
  assert.deepEqual(codes(errors(check(bench(a).hide(c.in.line)))), ["B003"]);
});

// ---- rule 5: keys ----

test("S129: a key two automatic Controls claim names both and asks to share, hide or write each own wire", () => {
  const G = pane(), a = P(G, "a"), b = P(G, "b");
  const ds = errors(check(bench(a, b)));
  assert.deepEqual(codes(ds), ["S129"]);
  const [d] = ds;
  assert.match(d.message, /KeyW/);
  assert.match(d.message, /'a\.wrap' and 'b\.wrap'/);
  assert.match(d.tip, /\.wire\(page\.out\.wrap, a\.in\.wrap\)\.wire\(page\.out\.wrap, b\.in\.wrap\)/);
  assert.match(d.tip, /\.hide\(b\.in\.wrap\)/);
  assert.match(d.tip, /\.wire\(page\.out\["a\.wrap"\], a\.in\.wrap\)\.wire\(page\.out\["b\.wrap"\], b\.in\.wrap\)/);
});

test("each of S129's three fixes builds", () => {
  const G = pane(), a = P(G, "a"), b = P(G, "b");
  const shared = bench(a, b).wire(page.out.wrap, a.in.wrap).wire(page.out.wrap, b.in.wrap);
  assert.deepEqual(check(shared), []);
  assert.deepEqual(check(bench(a, b).hide(b.in.wrap)), []);
  const own = bench(a, b).wire(page.out["a.wrap"], a.in.wrap).wire(page.out["b.wrap"], b.in.wrap);
  const ds = check(own);
  assert.deepEqual(codes(ds), ["S121"], "both written: the part handed to .part first takes the key, as a warning, and neither wire is redundant");
  assert.match(ds[0].message, /'a\.wrap', declared first, takes it/);
});

test("S129 when only one of the two is automatic: its own wire is what is asked for, and sharing where declarations are equal", () => {
  const G = pane(), a = P(G, "a"), b = P(G, "b"), c = P(G, "c");
  const base = () => bench(a, b, c).wire(page.out.wrap, a.in.wrap).wire(page.out.wrap, b.in.wrap);
  const [d] = errors(check(base()));
  assert.equal(d.code, "S129");
  assert.match(d.message, /'wrap' and 'c\.wrap'/);
  assert.match(d.tip, /\.wire\(page\.out\.wrap, c\.in\.wrap\)/);
  assert.match(d.tip, /\.hide\(c\.in\.wrap\)/);
  assert.match(d.tip, /\.wire\(page\.out\["c\.wrap"\], c\.in\.wrap\)/);
});

test("S129 offers no sharing between Controls of different names or declarations", () => {
  const G = pane("pane", { controls: { zoom: { kind: "number", min: 0, max: 1, value: 0, keys: { down: ["KeyA"] } } } });
  const H = pane("wide", { controls: { wrap: { kind: "toggle", value: false, keys: ["KeyA"] } } });
  const [d] = errors(check(bench(G("a"), H("b"))));
  assert.equal(d.code, "S129");
  assert.doesNotMatch(d.tip, /share/);
});

test("S129 is placed at the .part of the second Control's part", () => {
  const G = pane(), a = P(G, "a"), b = P(G, "b");
  const w = workbench("bench").part(a);
  const line = Number(/:(\d+):\d+\)?$/.exec(new Error().stack.split("\n")[1])[1]) + 1;
  const x = w.part(b).clock("none").show("controls");
  assert.equal(of(check(x), "S129")[0].loc.start.line, line);
});

test("one part's own two Controls on one key are its package's own choice: S121, not S129", () => {
  const G = pane("pane", { controls: { zoom: { kind: "number", min: 0, max: 1, value: 0, keys: { down: ["KeyA"] } }, wrap: { kind: "toggle", value: false, keys: ["KeyA"] } } });
  assert.deepEqual(codes(check(bench(G("a")))), ["S121"]);
});

// ---- rule 6: redundant wires ----

test("S130: a part's own Control wired into its own input says what the automatic wire says", () => {
  const G = pane("pane", { controls: plain() }), a = G("a");
  for (const spelled of [page.out.zoom, page.out["a.zoom"]]) {
    const ds = check(bench(a).wire(spelled, a.in.zoom));
    assert.deepEqual(codes(ds), ["S130"]);
    assert.equal(ds[0].severity, "warning");
    assert.match(ds[0].tip, /delete it/);
    assert.match(ds[0].message, /page\.out\.a\.zoom/);
  }
});

test("S130 for a part's own Control that also feeds another part: its own wire still only repeats", () => {
  const G = pane("pane", { controls: plain() }), a = G("a"), b = G("b");
  const ds = check(bench(a, b).wire(page.out["a.zoom"], a.in.zoom).wire(page.out["a.zoom"], b.in.zoom));
  assert.deepEqual(codes(ds), ["S130"]);
});

test("no S130 for a shared Control two parts take, or one that feeds another part as well", () => {
  const G = pane("pane", { controls: plain() }), a = G("a"), b = G("b"), c = printer()("c");
  assert.deepEqual(check(bench(a, b).wire(page.out.zoom, a.in.zoom).wire(page.out.zoom, b.in.zoom)), []);
  assert.deepEqual(check(bench(a, c).wire(page.out.text, a.in.text).wire(page.out.text, c.in.line)), []);
  assert.deepEqual(check(bench(a).wire(page.out.text, a.in.text).wire(page.out.text, a.in.other)), []);
});

test("no S130 for a wire with options, into another input, or into another part", () => {
  const G = pane("pane", { controls: plain() }), a = G("a"), b = G("b");
  assert.deepEqual(check(bench(a).wire(page.out.zoom, a.in.zoom, { delay: true })), []);
  assert.deepEqual(check(bench(a).wire(page.out.text, a.in.other)), []);
  assert.deepEqual(check(bench(a, b).wire(page.out["a.zoom"], b.in.zoom)), []);
});

test("S130 for a wire whose options are all left at their defaults", () => {
  const a = pane("pane", { controls: plain() })("a");
  assert.deepEqual(codes(check(bench(a).wire(page.out.zoom, a.in.zoom, { delay: false }))), ["S130"]);
});

test("no S130 for a wire a key clash asked for, even where only one Control is written", () => {
  const G = pane(), a = P(G, "a"), b = P(G, "b");
  const ds = check(bench(a, b).wire(page.out["a.wrap"], a.in.wrap));
  assert.deepEqual(codes(ds), ["S129"]);
});

test("S130 is placed at its .wire", () => {
  const a = pane("pane", { controls: plain() })("a");
  const w = bench(a);
  const line = Number(/:(\d+):\d+\)?$/.exec(new Error().stack.split("\n")[1])[1]) + 1;
  const x = w.wire(page.out.zoom, a.in.zoom);
  assert.equal(check(x)[0].loc.start.line, line);
});

// ---- diagnostics of the automatic wire ----

test("S116 on an automatic wire says to write the wire to give it options", () => {
  const a = pane("pane", { controls: { zoom: { kind: "number", min: 0, max: 1, value: 0, perFrame: 8 } }, events: { zoom: 2, text: 1, wrap: 1, other: 1 }, clock: () => ({ frame: true }) })("a");
  const [d] = of(check(workbench("bench").part(a).show("controls")), "S116");
  assert.equal(d.severity, "warning");
  assert.match(d.tip, /\.wire\(page\.out\["a\.zoom"\], a\.in\.zoom, \{ overflow/);
});

test("a wire into an input the part lacks holds that Control's automatic wire back, so nothing more is said", () => {
  const G = pane(), a = P(G, "a"), b = P(G, "b");
  assert.deepEqual(codes(check(bench(a, b).wire(page.out.wrap, b.in.wrpa))), ["B003"]);
  // from another part, which input was meant is not known, so all of the part's are held back
  const c = printer()("c");
  assert.deepEqual(codes(check(bench(a, b, c).wire(c.out.line, b.in.wrpa))), ["B003"]);
});

// ---- rule 7: a Program played alone ----

test("presetOf writes no page wire: the check wires each Control to its input", () => {
  const G = pane("pane", { controls: plain() });
  const b = run(() => presetOf(G("one")));
  assert.deepEqual(b.diagnostics, []);
  const r = composedOf(b.record).composed;
  assert.deepEqual(wiresOf(r), ["page.out.one.text one.in.text", "page.out.one.zoom one.in.zoom"]);
  assert.deepEqual(r.parts.map((p) => p.name), ["page", "one"]);
});

test("presetOf with wirePage: false hides every Control, so a test sends its records through `in`", () => {
  const G = pane("pane", { controls: plain() });
  const b = run(() => presetOf(G("one"), { wirePage: false }));
  assert.deepEqual(b.diagnostics, []);
  const r = composedOf(b.record).composed;
  assert.deepEqual(r.wires, []);
  assert.deepEqual(r.parts.map((p) => p.name), ["one"]);
});

test("S120 is retired, and the new codes are listed", () => {
  assert.equal(Object.hasOwn(WORKBENCH_CODES, "S120"), false);
  for (const c of ["S129", "S130"]) assert.ok(Object.hasOwn(WORKBENCH_CODES, c), c);
});

// ---- fix text a person can follow ----

test("S129's share fix says its wires take the place of any already into those inputs", () => {
  const G = pane(), a = P(G, "a"), b = P(G, "b"), c = P(G, "c");
  // a and b already share; the fix lists their wires again, which added beside the first would be S112
  const [d] = errors(check(bench(a, b, c).wire(page.out.wrap, a.in.wrap).wire(page.out.wrap, b.in.wrap)));
  assert.match(d.tip, /share them, with these in place of any \.hide or wire already on those inputs: \.wire/);
});

test("S111 offers no sharing of a Control that is always its part's own", () => {
  const keyed = { zoom: { kind: "number", min: 0, max: 1, value: 0, each: () => [{ key: "x" }] } };
  const a = tiny("keyed", { state: { got: list("f64", 100) }, inputs: false, ports: { in: { zoom: { seam: "Event<{ key: str, value: f64 }>" } } } }, { clock: () => ({ demand: true }), init: () => ({ got: [] }), events: { in: { zoom: 8 } }, step: (s) => s }).grammar;
  defineUI(a, { controls: keyed });
  const c = tiny("sink", { state: { got: list("f64", 100) }, inputs: false, ports: { in: { zoom: { seam: "Event<{ key: str, value: f64 }>" } } } }, { clock: () => ({ demand: true }), init: () => ({ got: [] }), events: { in: { zoom: 8 } }, step: (s) => s }).grammar;
  const w = (x, y) => bench(x, y).wire(page.out.zoom, y.in.zoom);
  const [d] = of(check(w(a("a"), c("c"))), "S111");
  assert.match(d.tip, /page\.out\["a\.zoom"\]/);
  assert.doesNotMatch(d.tip, /share/);
});

test("S111 for a hidden or fed input says sharing takes the place of what holds it", () => {
  const a = pane("pane", { controls: plain() })("a"), c = printer()("c");
  const [d] = of(check(bench(a, c).hide(a.in.zoom).wire(page.out.zoom, c.in.line)), "S111");
  assert.match(d.tip, /share one: also write \.wire\(page\.out\.zoom, a\.in\.zoom\), in place of any \.hide or wire already on that input/);
});

// ---- a shared Control into another input of a part ----

const from = (r, to) => r.wires.find((w) => w.to === to)?.from;

test("a shared page Control wired into another input of a part keeps feeding it, though the part declares the name; the part's own input still gets its own", () => {
  const G = pane("pane", { controls: plain() }), a = G("a"), b = G("b");
  const w = bench(a, b).wire(page.out.text, a.in.text).wire(page.out.text, b.in.other);
  assert.deepEqual(check(w), []);
  const r = built(w);
  assert.deepEqual([from(r, "a.in.text"), from(r, "b.in.other"), from(r, "b.in.text")], ["page.out.text", "page.out.text", "page.out.b.text"]);
  assert.equal(r.viewControls["b.view.sheet"].text, "b.text");
});

test("in one part alone, the shared Control into another input stays apart from the part's own, and no S130 asks to delete either", () => {
  const a = pane("pane", { controls: plain() })("a");
  const other = bench(a).wire(page.out.text, a.in.other);
  assert.deepEqual(check(other), []);
  assert.deepEqual([from(built(other), "a.in.other"), from(built(other), "a.in.text")], ["page.out.text", "page.out.a.text"]);
  const both = bench(a).wire(page.out.text, a.in.text).wire(page.out.text, a.in.other);
  assert.deepEqual(check(both), []);
  assert.deepEqual([from(built(both), "a.in.other"), from(built(both), "a.in.text")], ["page.out.text", "page.out.text"]);
});

test("a hidden input beside a shared Control in another: the shared one reaches the part, and its view plays it", () => {
  const a = pane("pane", { controls: plain() })("a");
  const w = bench(a).wire(page.out.text, a.in.other).hide(a.in.text);
  assert.deepEqual(check(w), []);
  assert.equal(built(w).viewControls["a.view.sheet"].text, "text");
});

test("no S130 for the wire whose page name makes another wire of that part mean its own Control", () => {
  const a = pane("pane", { controls: plain() })("a");
  const w = bench(a).wire(page.out["a.text"], a.in.text).wire(page.out.text, a.in.other);
  assert.deepEqual(check(w), []);
  assert.deepEqual([from(built(w), "a.in.other"), from(built(w), "a.in.text")], ["page.out.a.text", "page.out.a.text"]);
});

test("S130 stays where the page name is written elsewhere too, since deleting the wire changes nothing", () => {
  const G = pane("pane", { controls: plain() }), a = G("a"), b = G("b");
  const w = bench(a, b).wire(page.out["a.text"], a.in.text).wire(page.out.text, a.in.other).wire(page.out["a.text"], b.in.text);
  assert.deepEqual(codes(check(w)), ["S130"]);
});

test("S119 for a differing declaration shared into another input names that wire, and its fix builds", () => {
  const wide = plain();
  wide.text.max = 64;
  const a = pane("pane", { controls: plain() })("a"), b = pane("wide", { controls: wide })("b");
  const [d] = errors(check(bench(a, b).wire(page.out.text, a.in.text).wire(page.out.text, b.in.other)));
  assert.equal(d.code, "S119");
  assert.match(d.tip, /\.wire\(page\.out\["b\.text"\], b\.in\.other\)/);
  assert.doesNotMatch(d.tip, /into b\.in\.text/);
  assert.deepEqual(errors(check(bench(a, b).wire(page.out.text, a.in.text).wire(page.out["b.text"], b.in.other))), []);
});

/** A mixer with two inputs of one seam, the first of which has a keyed Control. */
function keyed() {
  const t = tiny("keyed", { state: { got: list("f64", 100) }, inputs: false, ports: { in: { zoom: { seam: NUMBER }, extra: { seam: NUMBER } } } }, { clock: () => ({ demand: true }), init: () => ({ got: [] }), events: { in: { zoom: 8, extra: 8 } }, step: (s) => s });
  defineUI(t.grammar, { controls: { zoom: { kind: "number", min: 0, max: 1, value: 0, keys: { down: ["KeyA"] } } } });
  return t.grammar;
}

test("a keyed shared Control into another input of its only part is S129 against the part's own, and each fix builds", () => {
  const k = keyed()("k");
  const [d] = errors(check(bench(k).wire(page.out.zoom, k.in.extra)));
  assert.equal(d.code, "S129");
  assert.match(d.message, /'k\.zoom' and 'zoom'|'zoom' and 'k\.zoom'/);
  assert.equal(d.tip.match(/\.wire\(page\.out\.zoom, k\.in\.zoom\)/g).length, 1);
  assert.doesNotMatch(d.tip, /own wire/);
  assert.deepEqual(check(bench(k).wire(page.out.zoom, k.in.extra).wire(page.out.zoom, k.in.zoom)), []);
  assert.deepEqual(check(bench(k).wire(page.out.zoom, k.in.extra).hide(k.in.zoom)), []);
});

test("S129 between a shared Control two parts take and the second's own lists each share wire once", () => {
  const G = keyed(), a = G("a"), b = G("b");
  const [d] = errors(check(bench(a, b).wire(page.out.zoom, a.in.zoom).wire(page.out.zoom, b.in.extra)));
  assert.equal(d.code, "S129");
  assert.equal(d.tip.match(/\.wire\(page\.out\.zoom, b\.in\.zoom\)/g).length, 1);
  assert.deepEqual(check(bench(a, b).wire(page.out.zoom, a.in.zoom).wire(page.out.zoom, b.in.extra).wire(page.out.zoom, b.in.zoom)), []);
});

test("S129 offers no own wire where naming a part's own would take that part's share of the name, and the fixes left keep it", () => {
  const G = keyed(), a = G("a"), b = G("b");
  const base = () => bench(a, b).wire(page.out.zoom, a.in.extra);
  const d = errors(check(base())).find((x) => /'a\.zoom' and 'b\.zoom'/.test(x.message));
  assert.doesNotMatch(d.tip, /own wire/);
  assert.match(d.tip, /share them.*hide one: \.hide\(a\.in\.zoom\) or \.hide\(b\.in\.zoom\)/);
  const shared = base().wire(page.out.zoom, a.in.zoom).wire(page.out.zoom, b.in.zoom);
  assert.deepEqual(check(shared), []);
  assert.equal(from(built(shared), "a.in.extra"), "page.out.zoom");
});

test("S129 against a Control of another name offers no own wire either, where the part shares the first's name", () => {
  const t = tiny("other", { state: { got: list("f64", 100) }, inputs: false, ports: { in: { wrap: { seam: FLAG } } } }, { clock: () => ({ demand: true }), init: () => ({ got: [] }), events: { in: { wrap: 8 } }, step: (s) => s });
  defineUI(t.grammar, { controls: { wrap: { kind: "toggle", value: false, keys: ["KeyA"] } } });
  const a = keyed()("a"), b = t.grammar("b");
  const pair = (w) => errors(check(w)).find((x) => /'a\.zoom' and 'b\.wrap'/.test(x.message));
  assert.doesNotMatch(pair(bench(a, b).wire(page.out.zoom, a.in.extra)).tip, /own wire/);
  assert.match(pair(bench(a, b)).tip, /own wire, \.wire\(page\.out\["a\.zoom"\], a\.in\.zoom\)\.wire\(page\.out\["b\.wrap"\], b\.in\.wrap\)/);
});

test("S119's fix keeps the options of a wire it asks to rewrite, and the rewrite builds with them", () => {
  const wide = plain();
  wide.text.max = 64;
  const t = tiny("renamed", { state: { got: list("f64", 100) }, inputs: false, ports: { in: { text: { seam: TEXT }, other: { seam: "Event<{ line: str }>" } } } }, { clock: () => ({ demand: true }), init: () => ({ got: [] }), events: { in: { text: 8, other: 8 } }, step: (s) => s });
  defineUI(t.grammar, { controls: { text: wide.text } });
  const a = pane("pane", { controls: plain() })("a"), b = t.grammar("b");
  const options = { rename: { value: "line" } };
  const [d] = errors(check(bench(a, b).wire(page.out.text, a.in.text).wire(page.out.text, b.in.other, options)));
  assert.equal(d.code, "S119");
  assert.match(d.tip, /\.wire\(page\.out\["b\.text"\], b\.in\.other\) with the options that wire had/);
  assert.deepEqual(errors(check(bench(a, b).wire(page.out.text, a.in.text).wire(page.out["b.text"], b.in.other, options))), []);
});

/** A mixer whose zoom Control the page steps past what its input takes, so that input's page wire is warned of (S116). */
function narrow() {
  const t = tiny("twozoom", { state: { got: list("f64", 100) }, inputs: false, ports: { in: { zoom: { seam: NUMBER }, extra: { seam: NUMBER } } } }, { clock: () => ({ frame: true }), init: () => ({ got: [] }), events: { in: { zoom: 2, extra: 8 } }, step: (s) => s });
  defineUI(t.grammar, { controls: { zoom: { kind: "number", min: 0, max: 1, value: 0, perFrame: 8 } } });
  return t.grammar;
}
const queued = (w) => of(check(w), "S116").find((d) => d.message.includes("k.in.zoom"));

test("S116 offers no written own wire where naming a part's own would take that part's share of the name", () => {
  const k = narrow()("k");
  const base = () => workbench("bench").part(k).wire(page.out.zoom, k.in.extra).show("controls");
  assert.equal(from(built(base()), "k.in.extra"), "page.out.zoom");
  assert.doesNotMatch(queued(base()).tip, /write it/);
});

test("S116 still shows how to write an automatic wire where the part shares nothing of the name, and that wire builds", () => {
  const k = narrow()("k");
  const base = () => workbench("bench").part(k).show("controls");
  assert.match(queued(base()).tip, /write it: \.wire\(page\.out\["k\.zoom"\], k\.in\.zoom, \{ overflow/);
  assert.deepEqual(errors(check(base().wire(page.out["k.zoom"], k.in.zoom, { overflow: "keepLast" }))), []);
});

test("the wire S111 no longer offers is one that would move the sharing part's own wire", () => {
  const k = keyed()("k"), r = numbers()("r");
  assert.equal(from(built(bench(k, r).wire(page.out.zoom, k.in.extra).wire(page.out["k.zoom"], r.in.num)), "k.in.extra"), "page.out.k.zoom");
});

/** A part with a number input and no UI. */
const numbers = () => tiny("numbers", { state: { n: "f64" }, inputs: false, ports: { in: { num: { seam: NUMBER } } } }, { clock: () => ({ demand: true }), init: () => ({ n: 0 }), events: { in: { num: 8 } }, step: (s) => s }).grammar;

test("S111 names no part's own Control whose naming would take that part's share of the name", () => {
  const k = keyed()("k"), r = numbers()("r");
  const [d] = of(errors(check(bench(k, r).wire(page.out.zoom, k.in.extra).wire(page.out["r.zoom"], r.in.num))), "S111");
  assert.doesNotMatch(d.tip, /k\.zoom/);
  assert.match(d.tip, /page\.out\.zoom/);
});

test("S111 names a part's own Control where the part shares nothing of the name", () => {
  const k = keyed()("k"), r = numbers()("r");
  const [d] = of(errors(check(bench(k, r).wire(page.out["r.zoom"], r.in.num))), "S111");
  assert.match(d.tip, /page\.out\["k\.zoom"\]/);
});

// ---- what a view may reach after .hide ----

test("a part's own Control that stays on the page for another part is still its view's, its own input being hidden", () => {
  const G = pane("pane", { controls: plain() }), a = G("a"), b = G("b");
  const r = built(bench(a, b).hide(a.in.zoom).wire(page.out["a.zoom"], b.in.zoom));
  assert.equal(r.viewControls["a.view.sheet"].zoom, "a.zoom");
});

after(spokenInItsOwnWords);
