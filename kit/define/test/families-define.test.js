// Declaring ports that follow the Program: `each`, `to` and `declared`. What defineDialect refuses (D024), what
// defineGrammar refuses (D031, D011), what lowering refuses of a declared value (D027) and what it hands on.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, exact, name, data, program, handle, oneOf, DefinitionError } from "../index.js";
import { rack, board, sender, bell, dialectOf, RACK_PORTS } from "../fixtures/families.js";

/** @param {() => unknown} make @returns {any[]} the diagnostics it refused with ([] when it defines clean) */
function refused(make) {
  try { make(); } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    return /** @type {any[]} */ (e.diagnostics);
  }
  return [];
}
/** @param {any} ports */
const dialect = (ports) => refused(() => dialectOf("d", { ports }));
const out = (/** @type {any} */ p) => dialect({ out: { p } });
const inp = (/** @type {any} */ p) => dialect({ in: { p } });
/** @param {any[]} ds */
const codes = (ds) => ds.map((x) => x.code);
const EVENT = "Event<{ n: f64 }>";

// ---- each ----

test("each is taken on an Event output, an Event input and a value input, and the Dialect keeps them apart from its ports", () => {
  const d = /** @type {any} */ (rack().dialect);
  assert.deepEqual(Object.keys(d.seams.out), []);
  assert.deepEqual(Object.keys(d.seams.in), ["master"]);
  assert.deepEqual(Object.keys(d.seams.families.out), ["peak"]);
  assert.deepEqual(Object.keys(d.seams.families.in), ["cue", "level"]);
  const { peak } = d.seams.families.out, { cue, level } = d.seams.families.in;
  assert.deepEqual([peak.family, peak.of, peak.seamText, peak.note], ["each", "channel", "Event<{ db: f64 }>", "a peak on this channel"]);
  assert.deepEqual([cue.family, cue.delivery], ["each", { keepLast: 4 }]);
  assert.deepEqual([level.default, level.required], [1, false]);
});

test("a family input needs no inputs object, and no lambda reads it", () => {
  assert.deepEqual(inp({ each: "n", seam: "f64", default: 0 }), []);
  assert.deepEqual(codes(inp({ seam: "f64", default: 0 })), ["D029"]);
  assert.deepEqual(codes(inp({ each: "n", seam: "f64", default: 0, type: "f64" })), ["D024"]);
  const record = inp({ each: "n", seam: EVENT, note: "n", record: { name: "ev", slots: ["s"] } });
  assert.deepEqual(codes(record), ["D024"]);
  assert.match(record[0].message, /lambda/);
});

test("D024: each or to that is not a namespace name, both on one port, or each on a value output", () => {
  assert.deepEqual(out({ each: "n", seam: EVENT, note: "n" }), []);
  assert.deepEqual(codes(out({ each: 3, seam: EVENT, note: "n" })), ["D024"]);
  assert.deepEqual(codes(out({ each: "two words", seam: EVENT, note: "n" })), ["D024"]);
  assert.deepEqual(codes(out({ to: ["n"], note: "n" })), ["D024"]);
  assert.deepEqual(codes(out({ each: "n", to: "n", note: "n" })), ["D024"]);
  const value = out({ each: "n", seam: "f64", from: "level", note: "n" });
  assert.deepEqual(codes(value), ["D024"]);
  assert.match(value[0].message, /not built/);
});

test("D024: to on an input or with a seam; a to output takes only a note", () => {
  assert.deepEqual(out({ to: "n", note: "what is sent" }), []);
  assert.deepEqual(codes(inp({ to: "n", note: "n" })), ["D024"]);
  assert.deepEqual(codes(out({ to: "n", seam: EVENT, note: "n" })), ["D024"]);
  assert.deepEqual(codes(out({ to: "n" })), ["D024"]);
  assert.deepEqual(codes(out({ to: "n", from: "level", note: "n" })), ["D026"]);
  assert.deepEqual(codes(out({ to: "n", note: "n", each: undefined, max: 3 })), ["D024"]);
});

test("D024: an each port still needs a seam, a note and, as a value input, a default or required", () => {
  assert.deepEqual(codes(out({ each: "n", note: "n" })), ["D024"]);
  assert.deepEqual(codes(out({ each: "n", seam: EVENT })), ["D024"]);
  assert.deepEqual(codes(inp({ each: "n", seam: "f64" })), ["D028"]);
  assert.deepEqual(inp({ each: "n", seam: "f64", required: true }), []);
});

// ---- declared ----

test("declared is taken on a value output in place of from, and needs no state", () => {
  const made = defineDialect(/** @type {any} */ ({ name: "d", numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, text: () => "", ports: { out: { p: { seam: "f64", declared: () => 1, note: "one" } } } }));
  const p = /** @type {any} */ (made).seams.out.p;
  assert.equal(typeof p.declared, "function");
  assert.deepEqual([p.seamText, p.note, p.from], ["f64", "one", undefined]);
});

test("D024: declared with from, on an input, on an Event output, with each, not a function, or with no note", () => {
  const f = () => 1;
  assert.deepEqual(out({ seam: "f64", declared: f, note: "n" }), []);
  assert.deepEqual(codes(out({ seam: "f64", declared: f, from: "level", note: "n" })), ["D024"]);
  assert.deepEqual(codes(inp({ seam: "f64", default: 1, declared: f, note: "n" }))[0], "D024");
  assert.deepEqual(codes(out({ seam: EVENT, declared: f, note: "n" })), ["D024"]);
  assert.deepEqual(codes(out({ seam: "f64", declared: f, each: "n", note: "n" })), ["D024"]);
  assert.deepEqual(codes(out({ seam: "f64", declared: 3, note: "n" })), ["D024"]);
  assert.deepEqual(codes(out({ seam: "f64", declared: f })), ["D024"]);
});

// ---- D031, D011: the Grammar against the families ----

/** A Grammar over a Dialect with these ports. @param {any} ports @param {Record<string, any>} slots */
const grammar = (ports, slots) => refused(() => defineGrammar(dialectOf("g", { ports }), { root: "g", constructs: { g: { opens: [name()], slots } } }));
const EACH = { out: { p: { each: "n", seam: EVENT, note: "n" } } };
const TO = { out: { p: { to: "u", note: "n" } } };
const HELD = { unit: { kind: "decl", args: [program("u")] } };
const named = (/** @type {any} */ h) => ({ ...HELD, say: { kind: "decl", args: [h] } });
const EV = handle("in", { of: "u", kind: "event" });

test("D031: each names a namespace a name() or a program() of the Grammar declares", () => {
  assert.deepEqual(grammar(EACH, { n: { kind: "decl", args: [name("n")] } }), []);
  assert.deepEqual(grammar(EACH, { n: { kind: "decl", args: [program("n")] } }), []);
  const chan = { out: { p: { ...EACH.out.p, each: "channel" } } };
  const ds = grammar(chan, { n: { kind: "decl", args: [name("channels")] } });
  assert.deepEqual(codes(ds), ["D031"]);
  assert.match(ds[0].message, /did you mean 'channels'/i);
  assert.deepEqual(codes(grammar(EACH, {})), ["D031"]);
});

test("D031: each cannot name a namespace scoped within a construct, whose names repeat", () => {
  const ds = grammar(EACH, { n: { kind: "decl", args: [name("n", { within: "g" })] } });
  assert.deepEqual(codes(ds), ["D031"]);
  assert.match(ds[0].message, /within/);
});

test("D031: to names a program() namespace that a handle(\"in\") argument uses", () => {
  assert.deepEqual(grammar(TO, named(EV)), []);
  assert.deepEqual(grammar(TO, named(data({ list: [EV][0] }))), []);
  const unknown = grammar(TO, { other: { kind: "decl", args: [program("uu")] }, say: { kind: "decl", args: [handle("in", { of: "uu", kind: "event" })] } });
  assert.deepEqual(codes(unknown), ["D031"]);
  assert.match(unknown[0].message, /did you mean 'uu'/i);
  const plain = grammar(TO, { u: { kind: "decl", args: [name("u")] } });
  assert.deepEqual(codes(plain), ["D031"]);
  assert.match(plain[0].message, /program\(\)/);
  const unused = grammar(TO, named(handle("out", { of: "u" })));
  assert.deepEqual(codes(unused), ["D031"]);
  assert.match(unused[0].message, /handle\("in"/);
});

test("D031: every handle(\"in\") place of a to namespace takes kind \"event\"", () => {
  const both = (/** @type {any} */ h) => grammar(TO, { ...named(EV), more: { kind: "decl", args: [h] } });
  assert.deepEqual(both(handle("out", { of: "u" })), []);
  assert.deepEqual(codes(both(handle("in", { of: "u" }))), ["D031"]);
  assert.deepEqual(codes(both(handle("in", { of: "u", kind: "value" }))), ["D031"]);
  assert.deepEqual(codes(both(handle(["in", "param"], { of: "u" }))), ["D031"]);
  assert.deepEqual(codes(both(data({ deep: handle("in", { of: "u" }) }))), ["D031"]);
  const family = both(handle("in", { of: "u", kind: "event", family: true }));
  assert.deepEqual(codes(family), ["D031"]);
  assert.match(family[0].message, /family/);
});

test("handle(…, { family }): true or left out, on an out or an in", () => {
  const takes = (/** @type {any} */ h) => grammar({ out: {} }, named(h));
  assert.deepEqual(takes(handle("out", { of: "u", family: true })), []);
  assert.deepEqual(takes(handle(["out", "in"], { of: "u", family: true, kind: "event" })), []);
  assert.deepEqual(codes(takes(handle("out", { of: "u", family: false }))), ["D011"]);
  assert.deepEqual(codes(takes(handle("param", { of: "u", family: true }))), ["D011"]);
  assert.deepEqual(codes(takes(handle(["out", "view"], { of: "u", family: true }))), ["D011"]);
});

test("a oneOf tells a family handle from a member handle, and two forms alike in that too are still D011", () => {
  const takes = (/** @type {any} */ a, /** @type {any} */ b) => grammar({ out: {} }, { ...HELD, other: { kind: "decl", args: [program("v")] }, say: { kind: "decl", args: [data({ k: oneOf(a, b) })] } });
  assert.deepEqual(takes(handle("out", { of: "u" }), handle("out", { of: "u", family: true })), []);
  assert.deepEqual(takes(handle("out", { of: "u" }), handle("out", { of: "v", family: true })), []);
  assert.deepEqual(codes(takes(handle("out", { of: "u" }), handle("out", { of: "v" }))), ["D011"]);
  assert.deepEqual(codes(takes(handle("out", { of: "u", family: true }), handle("out", { of: "v", family: true }))), ["D011"]);
});

// ---- D027, and what lowering hands on ----

/** @param {any} g @param {any} b */
const lowered = (g, b) => /** @type {any} */ (g.lower(b.build()));

test("lowering evaluates each declared output against the built record", () => {
  const g = board();
  const low = lowered(g, /** @type {any} */ (g("feet")).pedal("a", { travel: 1 }).pedal("b", { travel: 2 }));
  assert.deepEqual(low.diagnostics, []);
  assert.deepEqual(low.seams.declared, { names: ["a", "b"], size: { count: 2, first: "a" } });
});

test("D027: a declared function that throws, or whose result does not fit the seam, at the Dialect's line", () => {
  const four = (/** @type {any} */ g) => /** @type {any} */ (g("feet")).pedal("a", { travel: 1 }).pedal("b", { travel: 1 }).pedal("c", { travel: 1 }).pedal("d", { travel: 1 });
  const fail = (/** @type {any} */ declared, build = four) => {
    const g = board(declared);
    const ds = lowered(g, build(g)).diagnostics;
    assert.deepEqual(codes(ds), ["D027"]);
    assert.match(ds[0].file, /families\.js$/);
    return ds[0];
  };
  assert.match(fail({}).message, /output 'names'.*more than 3/);
  const one = (/** @type {any} */ g) => /** @type {any} */ (g("feet")).pedal("a", { travel: 1 });
  assert.match(fail({ count: () => { throw new Error("no feet"); } }, one).message, /output 'size'.*threw: no feet/);
  assert.match(fail({ count: () => ({ count: 1 }) }, one).message, /no 'first'/);
  assert.match(fail({ names: () => undefined }, one).message, /output 'names'/);
});

test("lowering hands on each family's members, in the order the record holds them", () => {
  const g = rack();
  const low = lowered(g, /** @type {any} */ (g("r")).channel("kick").channel("hat"));
  assert.deepEqual(low.seams.families, { out: { peak: { kick: {}, hat: {} } }, in: { cue: { kick: {}, hat: {} }, level: { kick: {}, hat: {} } } });
  const none = lowered(g, /** @type {any} */ (g("r")));
  assert.deepEqual(none.seams.families, { out: { peak: {} }, in: { cue: {}, level: {} } });
});

test("a to member names the input it came from; two calls that name one input share it, and no naming, no member", () => {
  const g = sender();
  const a = /** @type {any} */ (bell()("low")), b = /** @type {any} */ (board()("feet")).pedal("up", { travel: 1 });
  const made = /** @type {any} */ (g("s")).instrument(a).instrument(b).route("one", a.in.ring).route("two", b.in.stomp.up).also({ to: [a.in.ring, b.in.reset] });
  assert.deepEqual(lowered(g, made).seams.families.out.send, {
    "low.ring": { to: { part: "low", side: "in", name: "ring" } },
    "feet.stomp.up": { to: { part: "feet", side: "in", name: "stomp", member: "up" } },
    "feet.reset": { to: { part: "feet", side: "in", name: "reset" } },
  });
  assert.deepEqual(lowered(g, /** @type {any} */ (g("s")).instrument(bell()("low"))).seams.families.out.send, {});
});

test("a family of a program() namespace has one member per Program held there", () => {
  const g = defineGrammar(dialectOf("desk", { ports: RACK_PORTS_OF("strip") }), { root: "desk", constructs: { desk: { opens: [name()], slots: { strip: { kind: "decl", args: [program("strip")] } } } } });
  const made = /** @type {any} */ (g("d")).strip(bell()("left")).strip(bell()("right"));
  assert.deepEqual(lowered(g, made).seams.families.out.peak, { left: {}, right: {} });
});

/** The rack's output family over another namespace. @param {string} ns */
function RACK_PORTS_OF(ns) { return { out: { peak: { ...RACK_PORTS().out.peak, each: ns } } }; }
