// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// The page: its outputs are the parts' declared Controls (project/2026-11-27-controls-draft.md). `page.out.<control>`
// resolves from a part's UI, one name is one Control, and a page wire is judged as any wire. A keyed Control (`each`)
// and a Control with `to` belong to the part whose UI declares them (`<part>.<control>`). The parts are a keyboard
// synth, a drum machine, two FM synths of one package and a logger.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { defineUI, defineDialect, DefinitionError, list } from "../../define/index.js";
import { checkManifest } from "../../package/index.js";
import { tiny } from "../../run/test/helpers.js";
import { composedOf, page, PAGE, pageRuntimeFor } from "../index.js";
import * as language from "../index.js";
import { check, codes, errors, spokenInItsOwnWords, workbench } from "./helpers.js";

const NOTES = "Event<{ index: f64, on: bool, velocity: f64 }>";
const built = (w) => composedOf(w.build()).composed;
const of = (ds, code) => ds.filter((d) => d.code === code);

/** A package named `n` taking notes, a tempo and a word, with these Controls in its UI. */
function part(n, controls, more = {}) {
  const t = tiny(n, {
    state: { got: list("f64", 100) }, inputs: false,
    ports: { in: { notes: { seam: NOTES }, tempo: { seam: "Event<{ value: f64 }>" }, word: { seam: "Event<{ value: str }>" } }, out: {} },
    frames: { px: { dims: 2, note: "pixels", extent: () => ({ min: [0, 0], max: [10, 10] }) } },
  }, { clock: () => ({ frame: true }), init: () => ({ got: [] }), events: { in: { notes: 64, tempo: 4, word: 4 } }, step: (s) => s });
  defineUI(t.grammar, { controls, ...more });
  return t.grammar;
}
const keys = () => part("keys", { notes: { kind: "triggers", count: 12, keys: ["KeyA", "KeyS"] }, tempo: { kind: "number", min: 40, max: 240, value: 120 } });
const drums = () => part("drums", { notes: { kind: "triggers", count: 12, keys: ["KeyA", "KeyS"] } });

test("page.out.<control> resolves from a part's UI, and the composed page lists the Control", () => {
  const p = keys()("synth");
  const r = built(workbench("play").part(p).wire(page.out.notes, p.in.notes).show("controls"));
  const pg = r.parts.find((x) => x.name === "page");
  assert.deepEqual({ kind: pg.controls.notes.kind, seam: pg.controls.notes.seam, records: pg.controls.notes.records, perFrame: pg.controls.notes.perFrame }, { kind: "triggers", seam: NOTES, records: "delta", perFrame: 32 });
  assert.equal(pg.controls.tempo.records, "state");
  assert.deepEqual(r.wires.map((w) => [w.from, w.to]), [["page.out.notes", "synth.in.notes"]]);
});

test("S111 for a Control no UI declares, with a did-you-mean and the Controls there are", () => {
  const p = keys()("synth");
  const [d] = of(check(workbench("play").part(p).wire(page.out.note, p.in.notes).show("controls")), "S111");
  assert.match(d.message, /Did you mean 'notes'\?/);
  assert.match(d.message, /notes, tempo/);
});

test("two equal declarations are one Control wired to two parts; differing ones are S119, and one with `to` declared twice is each part's own", () => {
  const a = keys()("synth"), b = drums()("kit");
  assert.deepEqual(errors(check(workbench("play").part(a).part(b).wire(page.out.notes, a.in.notes).wire(page.out.notes, b.in.notes).show("controls"))), []);
  const other = part("drums", { notes: { kind: "triggers", count: 8 } })("kit");
  const clash = of(check(workbench("play").part(keys()("synth")).part(other).show("controls")), "S119");
  assert.equal(clash.length, 1);
  assert.match(clash[0].message, /keys/);
  assert.match(clash[0].message, /drums/);
  const keyed = (n) => part(n, { tempo: { kind: "number", min: 40, max: 240, value: 120, to: "param.bpm" } });
  assert.deepEqual(of(check(workbench("play").part(keyed("keys")("a")).part(keyed("drums")("b")).show("controls")), "S119"), []);
});

test("S120 warns for a declared Control whose input nothing wires, and not once another part wires it", () => {
  const p = keys()("synth");
  const ds = of(check(workbench("play").part(p).wire(page.out.notes, p.in.notes).show("controls")), "S120");
  assert.equal(ds.length, 1);
  assert.equal(ds[0].severity, "warning");
  assert.match(ds[0].message, /tempo/);
  const q = tiny("seq", { state: { n: "f64" }, inputs: false, ports: { out: { tempo: { seam: "Event<{ value: f64 }>" } } } }, { clock: () => ({ frame: true }), init: () => ({ n: 0 }), step: (s) => s, events: { out: { tempo: 1 } } }).grammar("q");
  const p2 = keys()("synth");
  assert.deepEqual(of(check(workbench("play").part(p2).part(q).wire(page.out.notes, p2.in.notes).wire(q.out.tempo, p2.in.tempo).show("controls")), "S120"), []);
});

test("a page wire into an input of another seam is refused as any wire is", () => {
  const p = keys()("synth");
  const ds = errors(check(workbench("play").part(p).wire(page.out.tempo, p.in.word).show("controls")));
  assert.ok(ds.some((d) => /^S20/.test(d.code)), codes(ds).join(" "));
});

test("S116 counts each Control's perFrame, and says folds for state and carries over for delta", () => {
  const t = tiny("keys", { state: { got: list("f64", 100) }, inputs: false, ports: { in: { notes: { seam: NOTES }, tempo: { seam: "Event<{ value: f64 }>" } } } }, { clock: () => ({ frame: true }), init: () => ({ got: [] }), events: { in: { notes: 2, tempo: 2 } }, step: (s) => s });
  defineUI(t.grammar, { controls: { notes: { kind: "triggers", count: 12 }, tempo: { kind: "number", min: 40, max: 240, value: 120, perFrame: 8 } } });
  const p = t.grammar("synth");
  const ds = of(check(workbench("play").part(p).wire(page.out.notes, p.in.notes).wire(page.out.tempo, p.in.tempo).show("controls")), "S116");
  assert.equal(ds.length, 2, ds.map((d) => d.message).join("\n"));
  assert.match(ds.find((d) => /notes/.test(d.message)).message, /carries over/);
  assert.match(ds.find((d) => /tempo/.test(d.message)).message, /folds/);
});

/** A walker steered by buttons that takes 3 records a step: S116 on its page wire, with these wire options. */
function steered(options) {
  const W = tiny("walk", { state: { x: "f64", seen: list("f64", 10) }, inputs: false, ports: { in: { steer: { seam: "Event<{ right: bool }>", note: "the steering" } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ x: 0, seen: [] }), events: { in: { steer: 3 } }, step: (s) => s });
  defineUI(W.grammar, { controls: { steer: { kind: "buttons", buttons: ["right"] } } });
  const h = W.grammar("hero");
  return of(check(workbench("walk").part(h).wire(page.out.steer, h.in.steer, options).show("controls")), "S116")[0];
}

test("S116 on a page wire with max 3 says a step takes the first 2 in order, then the latest", () => {
  const d = steered();
  assert.equal(d.severity, "warning");
  assert.match(d.message, /folds: a step takes the first 2 in order, then the latest/);
});

test("S116 on a page wire with a wire's policy says the policy gives up the held-state guarantee", () => {
  const d = steered({ overflow: "keepFirst" });
  assert.equal(d.severity, "warning");
  assert.match(d.message, /replaces the page wire's fold, so the latest held state may not arrive/);
});

test("S121 warns for two Controls on one code, and not for one Control with two codes on one button", () => {
  const p = part("keys", { notes: { kind: "triggers", count: 4, keys: ["KeyA"] }, tempo: { kind: "number", min: 40, max: 240, value: 120, keys: { down: ["KeyA"], up: ["KeyD"] } } })("synth");
  const ds = of(check(workbench("play").part(p).wire(page.out.notes, p.in.notes).wire(page.out.tempo, p.in.tempo).show("controls")), "S121");
  assert.equal(ds.length, 1);
  assert.equal(ds[0].severity, "warning");
  assert.match(ds[0].message, /KeyA/);
  assert.match(ds[0].message, /notes/);
  assert.match(ds[0].message, /tempo/);
  const g = part("game", { tempo: { kind: "number", min: 0, max: 9, value: 1, keys: { up: ["ArrowUp", "KeyW"], down: ["ArrowDown"] } } })("g");
  assert.deepEqual(of(check(workbench("play").part(g).wire(page.out.tempo, g.in.tempo).show("controls")), "S121"), []);
});

// ---- part-qualified Controls ----

const RATIO = "Event<{ key: str, value: f64 }>";
/** The synth package: a keyed `ratio` (one knob per operator), a `gain` that writes back, a shared `hold`. */
function synth(controls) {
  const t = tiny("synth", {
    state: { got: list("f64", 100) }, inputs: false,
    ports: { in: { ratio: { seam: RATIO }, gain: { seam: "Event<{ value: f64 }>" }, hold: { seam: "Event<{ value: bool }>" } } },
  }, { clock: () => ({ frame: true }), init: () => ({ got: [] }), events: { in: { ratio: 8, gain: 4, hold: 4 } }, step: (s) => s });
  defineUI(t.grammar, {
    controls: controls ?? {
      ratio: { kind: "number", min: 0.25, max: 16, value: 1, each: () => [{ key: "a" }, { key: "b" }] },
      gain: { kind: "number", min: 0, max: 2, value: 1, to: "param.gain" },
      hold: { kind: "toggle", value: false },
    },
  });
  return t.grammar;
}
/** A part that logs operator values and has no UI. */
const logger = () => tiny("logger", { state: { got: list("f64", 100) }, inputs: false, ports: { in: { ratio: { seam: RATIO } } } }, { clock: () => ({ frame: true }), init: () => ({ got: [] }), events: { in: { ratio: 8 } }, step: (s) => s }).grammar;

/** Two synths from one package, each wired exactly as one played alone. */
function duo(s = synth()) {
  const lead = s("lead"), bass = s("bass");
  let w = workbench("duo").part(lead).part(bass).show("controls");
  for (const p of [lead, bass]) w = w.wire(page.out.ratio, p.in.ratio).wire(page.out.gain, p.in.gain).wire(page.out.hold, p.in.hold);
  return { s, lead, bass, w };
}

test("two instances of one package each keep their keyed Control and their Control with `to`: no S119", () => {
  const { w } = duo();
  assert.deepEqual(errors(check(w)).map((d) => `${d.code} ${d.message}`), []);
  const r = built(w);
  const controls = r.parts.find((p) => p.name === "page").controls;
  assert.deepEqual(Object.keys(controls), ["lead.ratio", "lead.gain", "hold", "bass.ratio", "bass.gain"]);
  assert.deepEqual([controls["lead.ratio"].part, controls["lead.ratio"].control, controls["lead.ratio"].keyed], ["lead", "ratio", true]);
  assert.deepEqual([controls["bass.gain"].part, controls["bass.gain"].control], ["bass", "gain"]);
  assert.equal(controls.hold.part, undefined, "a shared Control belongs to no one part");
  assert.deepEqual(r.wires.map((w2) => [w2.from, w2.to]), [
    ["page.out.lead.ratio", "lead.in.ratio"], ["page.out.lead.gain", "lead.in.gain"], ["page.out.hold", "lead.in.hold"],
    ["page.out.bass.ratio", "bass.in.ratio"], ["page.out.bass.gain", "bass.in.gain"], ["page.out.hold", "bass.in.hold"],
  ]);
});

test("one instance alone is part-qualified too, so adding a second renames nothing", () => {
  const lead = synth()("lead");
  const r = built(workbench("solo").part(lead).wire(page.out.ratio, lead.in.ratio).show("controls"));
  assert.deepEqual(Object.keys(r.parts.find((p) => p.name === "page").controls), ["lead.ratio", "lead.gain", "hold"]);
  assert.deepEqual(r.wires.map((w) => w.from), ["page.out.lead.ratio"]);
});

test("S119 still refuses two shared declarations of one name that differ, and a scoped one never clashes", () => {
  const a = synth(), b = synth({ hold: { kind: "toggle", value: true }, ratio: { kind: "number", min: 0, max: 1, value: 0, each: () => [{ key: "z" }] } });
  // one package's UI serving both parts: equal declarations
  assert.deepEqual(of(check(workbench("duo").part(a("lead")).part(a("bass")).show("controls")), "S119"), []);
  // two packages: the differing shared `hold` is S119; the differing keyed `ratio` is not
  const other = tiny("drone", { state: { got: list("f64", 100) }, inputs: false, ports: { in: { ratio: { seam: RATIO }, hold: { seam: "Event<{ value: bool }>" } } } }, { clock: () => ({ frame: true }), init: () => ({ got: [] }), events: { in: { ratio: 8, hold: 4 } }, step: (s) => s }).grammar;
  defineUI(other, { controls: { hold: { kind: "toggle", value: true }, ratio: { kind: "number", min: 0, max: 1, value: 0, each: () => [{ key: "z" }] } } });
  const clash = of(check(workbench("duo").part(a("lead")).part(other("pad")).show("controls")), "S119");
  assert.equal(clash.length, 1, clash.map((d) => d.message).join("\n"));
  assert.match(clash[0].message, /'hold'/);
  void b;
});

test("page.out.<control> into a part that does not declare it names no one part: S111 lists the qualified spellings; page.out[\"<part>.<control>\"] wires it", () => {
  const { s, lead, bass } = duo();
  const log = logger()("log");
  const base = () => workbench("duo").part(lead).part(bass).part(log).wire(page.out.ratio, lead.in.ratio).wire(page.out.ratio, bass.in.ratio).show("controls");
  const [d] = of(check(base().wire(page.out.ratio, log.in.ratio)), "S111");
  assert.ok(d, "an unqualified name into a part with no such Control is refused");
  assert.match(d.message, /lead\.ratio/);
  assert.match(d.message, /bass\.ratio/);
  assert.match(d.tip, /page\.out\["lead\.ratio"\]/);
  const ok = base().wire(page.out["bass.ratio"], log.in.ratio);
  assert.deepEqual(errors(check(ok)), []);
  assert.deepEqual(built(ok).wires.map((w) => w.from), ["page.out.lead.ratio", "page.out.bass.ratio", "page.out.bass.ratio"]);
  void s;
});

test("a shared Control and another part's scoped one of a name: page.out.<name> into the scoped owner wires its own", () => {
  // synth's gain has `to` (scoped: a.gain); mixer's gain is a plain knob (shared: gain); neither clashes
  const mk = (n, controls) => {
    const t = tiny(n, { state: { got: list("f64", 100) }, inputs: false, ports: { in: { gain: { seam: "Event<{ value: f64 }>" } } } },
      { clock: () => ({ frame: true }), init: () => ({ got: [] }), events: { in: { gain: 4 } }, step: (s) => s });
    defineUI(t.grammar, { controls });
    return t.grammar;
  };
  const a = mk("synth", { gain: { kind: "number", min: 0, max: 2, value: 1, to: "param.gain" } })("a");
  const b = mk("mixer", { gain: { kind: "number", min: 0, max: 2, value: 1 } })("b");
  const r = built(workbench("mix").part(a).part(b).wire(page.out.gain, a.in.gain).wire(page.out.gain, b.in.gain).show("controls"));
  assert.equal(r.wires.find((w) => w.to === "a.in.gain").from, "page.out.a.gain", "a's own Control feeds a");
  assert.equal(r.wires.find((w) => w.to === "b.in.gain").from, "page.out.gain", "the shared one feeds b");
});

// ---- the page's name, and what the module exports of the page ----

test("a Dialect named page is refused, and the tip says whose name it is", () => {
  assert.throws(() => defineDialect({ name: "page" }), (e) => {
    assert.ok(e instanceof DefinitionError);
    assert.deepEqual(e.diagnostics.map((d) => [d.code, d.path]), [["D007", ["name"]]]);
    assert.match(e.diagnostics[0].tip, /built-in page/);
    assert.doesNotMatch(e.diagnostics[0].tip, /glue/);
    return true;
  });
  assert.doesNotThrow(() => defineDialect({ name: "pages" }));
});

test("a package named page is refused by its manifest, and the fix says why", () => {
  const manifest = (name) => JSON.stringify({ name, version: "0.1.0", kit: "0.5", entry: { dialect: "a.js", grammar: "b.js" }, files: { "a.js": `sha256-${"A".repeat(43)}=`, "b.js": `sha256-${"A".repeat(43)}=` } });
  const refused = checkManifest(manifest("page"));
  assert.deepEqual(refused.diagnostics.map((d) => d.code), ["K002"]);
  assert.match(refused.diagnostics[0].fix, /built-in page/);
  assert.doesNotMatch(refused.diagnostics[0].fix, /glue/);
  assert.equal(refused.manifest, null);
  assert.deepEqual(checkManifest(manifest("pages")).diagnostics, []);
});

test("the built-in page is a part of its own Dialect, and its wire makes a view's Control playable", () => {
  const t = tiny("synth", { state: { got: list("f64", 8) }, inputs: false, ports: { in: { depth: { seam: "Event<{ value: f64 }>" } } } }, { clock: () => ({ tick: 1 / 30 }), init: () => ({ got: [] }), events: { in: { depth: 8 } }, step: (s) => s });
  defineUI(t.grammar, { views: { face: { element: "synth-face", module: "./face.js" } }, controls: { depth: { kind: "number", min: 0, max: 10, value: 0 } } });
  const a = t.grammar("a");
  const r = built(workbench("x").part(a).wire(page.out.depth, a.in.depth).show(a));
  assert.deepEqual(r.parts.filter((p) => p.dialect === PAGE).map((p) => p.name), [PAGE]);
  assert.equal(r.viewControls["a.view.face"].depth, "depth");
});

test("the module gives the page's runtime for queue sizing, and no fixed table of page controls", () => {
  for (const n of ["PAGE_CONTROLS", "PAGE_CHANGES_PER_FRAME", "pageInputProblem", "pageRuntime"]) assert.equal(n in language, false, n);
  assert.equal(typeof pageRuntimeFor, "function");
});

after(spokenInItsOwnWords);
