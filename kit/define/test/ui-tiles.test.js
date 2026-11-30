// @ts-nocheck: the declarations are wrong on purpose, which TypeScript cannot follow here.
// A tile is { title, body } and its body holds readouts (leaf kdLrFu): `place` and the component kinds row, col,
// control, param and action are refused with a tip that says what to write instead, so each test also builds the
// same UI without the retired part. The package is a water tank, which is no founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, defineUI, exact, name, tabs, UI_CODES, DefinitionError } from "../index.js";
import { KIT_VERSION } from "../version.js";

const dialect = defineDialect({
  name: "tank", numberType: "f64", spaces: { s: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
  slots: { v: { params: [], returns: "f64", space: "s" } }, state: { level: "f64" }, text: (s) => String(s.level),
});
const tank = defineGrammar(dialect, { root: "p", constructs: { p: { opens: [name()], slots: {} } } });

const stat = { kind: "stat", label: "level", value: "level" };
const controls = { fill: { kind: "number", min: 0, max: 1, value: 0, to: "param.rate" } };
const actions = { dump: { label: "Dump", module: "./dump.js", export: "dump", gives: "file" } };
/** A UI of one tile, with what is beside it. */
const one = (body, beside = {}, tile = {}) => ({ ...beside, tiles: { gauge: { title: "Gauge", ...tile, body } } });

function refused(decl) {
  try { defineUI(tank, decl); return []; } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    return e.diagnostics;
  }
}
const summary = (ds) => ds.map((d) => [d.code, d.path.join(".")]);

test("a tile is { title, body }: it builds, and its evaluated tile holds no place", () => {
  const ui = defineUI(tank, one([stat]));
  assert.deepEqual(Object.keys(ui.tiles.gauge), ["title", "body"]);
  const [tile] = ui.compile({}).evaluate({ level: 2 }, {}).tiles;
  assert.deepEqual(Object.keys(tile), ["id", "title", "body"]);
});

test("a tile's place is one U001 whose tip names the layout of views, whatever it holds", () => {
  for (const place of [{ splitLeft: "stage", size: 0.3 }, { tabWith: "text" }, {}, "stage", undefined, 5n]) {
    const ds = refused(one([stat], {}, { place }));
    assert.deepEqual(summary(ds), [["U001", "tiles.gauge.place"]], String(place));
    assert.match(ds[0].message, /no key 'place'/);
    assert.match(ds[0].tip, /remove place/);
    assert.match(ds[0].tip, /layout:/);
    for (const made of ["tabs", "split", "stack"]) assert.ok(ds[0].tip.includes(made), made);
  }
  assert.doesNotThrow(() => defineUI(tank, one([stat], { layout: tabs("controls", "text") })));
});

test("a tile that has place and is wrong elsewhere is told both, once each", () => {
  const ds = refused({ tiles: { gauge: { place: { splitBelow: "stage" }, body: [stat], size: 2 } } });
  assert.deepEqual(summary(ds).sort(), [["U001", "tiles.gauge"], ["U001", "tiles.gauge.place"], ["U001", "tiles.gauge.size"]]);
  assert.doesNotMatch(ds.map((d) => d.tip).join(" "), /use one of: title, place/);
});

test("row and col are U002, whose tip writes the readouts directly in the body", () => {
  for (const kind of ["row", "col"]) {
    const ds = refused(one([{ kind, items: [stat, stat] }]));
    assert.deepEqual(summary(ds), [["U002", "tiles.gauge.body.0.kind"]], kind);
    assert.ok(ds[0].message.includes(`"${kind}" is not a component kind`), ds[0].message);
    assert.match(ds[0].tip, /directly in the tile's body/);
    assert.match(ds[0].tip, /layout/);
  }
  assert.equal(defineUI(tank, one([stat, stat])).tiles.gauge.body.length, 2);
});

test("a control component is U002, whose tip sends the Control to controls and the controls view", () => {
  const ds = refused(one([stat, { kind: "control", control: "fill" }], { controls }));
  assert.deepEqual(summary(ds), [["U002", "tiles.gauge.body.1.kind"]]);
  assert.match(ds[0].tip, /controls: \{ <input>:/);
  assert.match(ds[0].tip, /"controls" view/);
  assert.match(ds[0].tip, /view of yours/);
  assert.deepEqual(Object.keys(defineUI(tank, one([stat], { controls, layout: "controls" })).controls), ["fill"]);
});

test("a param component is U002, whose tip says where params show and how to mark one", () => {
  const ds = refused(one([stat, { kind: "param", param: "rate" }]));
  assert.deepEqual(summary(ds), [["U002", "tiles.gauge.body.1.kind"]]);
  assert.match(ds[0].tip, /part's panel/);
  assert.match(ds[0].tip, /annotate: \{ params:/);
  assert.doesNotThrow(() => defineUI(tank, one([stat], { annotate: { params: { rate: { note: "per second" } } } })));
});

test("an action component is U002, whose tip keeps the action under actions", () => {
  const ds = refused(one([stat, { kind: "action", action: "dump" }], { actions }));
  assert.deepEqual(summary(ds), [["U002", "tiles.gauge.body.1.kind"]]);
  assert.match(ds[0].tip, /actions: \{ <action>:/);
  assert.deepEqual(Object.keys(defineUI(tank, one([stat], { actions })).actions), ["dump"]);
});

test("a retired kind's own keys are not judged, and a misspelled kind is never offered a retired one", () => {
  assert.deepEqual(summary(refused(one([{ kind: "row", items: [{ kind: "nope" }], zoom: 1 }]))), [["U002", "tiles.gauge.body.0.kind"]]);
  assert.deepEqual(summary(refused(one([{ kind: "control" }]))), [["U002", "tiles.gauge.body.0.kind"]]);
  const [d] = refused(one([{ kind: "rwo" }]));
  assert.equal(d.tip, "use one of: stat, check, table, plot, runs, text");
  assert.doesNotMatch(d.message, /Did you mean 'row'/);
});

test("a kind that is an Object.prototype member is not a retired kind", () => {
  for (const kind of ["constructor", "toString", "__proto__"]) {
    const [d] = refused(one([{ kind }]));
    assert.equal(d.tip, "use one of: stat, check, table, plot, runs, text", kind);
  }
});

test("the codes of a tile's placement and its forms retire with them, and the kit's version stands", () => {
  for (const c of ["U004", "U020"]) assert.ok(!(c in UI_CODES), c);
  assert.doesNotMatch(UI_CODES.U003, /place|cycle/);
  assert.doesNotMatch(UI_CODES.U012, /items/);
  assert.equal(KIT_VERSION, "0.5");
});

test("an annotate key that names no view, or one that takes no annotations, is still U003", () => {
  const [d] = refused({ annotate: { trace: { x: { note: "n" } } } });
  assert.equal(d.code, "U003");
  assert.match(d.message, /Did you mean 'traces'\?/);
  const [other] = refused({ annotate: { text: { x: { note: "n" } } } });
  assert.match(other.message, /takes no annotations/);
});

test("a tile id is any identifier, since no layout names a tile", () => {
  assert.doesNotThrow(() => defineUI(tank, { tiles: { stage: { title: "T", body: [stat] }, state: { title: "S", body: [stat] } } }));
  assert.deepEqual(summary(refused({ tiles: { "not ok": { title: "T", body: [stat] } } })), [["U011", "tiles.not ok"]]);
});
