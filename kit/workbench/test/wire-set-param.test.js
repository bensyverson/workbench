// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// Two wire forms: a wire constant, `{ set: { <field>: <value> } }` (literal data, checked against the consumer field's
// seam, never an override of a field the producer sends), and a wire into a build-time param,
// `.wire(<part>.out.<port>, <part>.param.<name>)` (from a value output only, checked against the param's declaration;
// kit/run applies it between instants).
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, defineRuntime, exact, vector, name, data, lambda, oneOf, list, struct } from "../../define/index.js";
import { composedOf, formatDiagnostic } from "../index.js";
import { check, codes, spokenInItsOwnWords, workbench } from "./helpers.js";

const port = (seam, more = {}) => ({ seam, note: "n", ...more });
const DEMAND = { demand: true };

/**
 * A tiny Dialect and Grammar with these ports, a number param slot (`param`, with min and max) and a string one
 * (`mode`, with options), and a runtime at `clock`.
 */
function tiny(n, ports, clock = DEMAND) {
  // a value output reads a constant of its seam's kind, so its lambda's type pairs with the seam
  const constant = (seam) => (seam === "bool" ? () => false : seam.startsWith("list") ? "items" : seam === "str" ? () => "calm" : () => 0);
  for (const p of Object.values(ports.out ?? {})) if (!p.seam.startsWith("Event")) p.from ??= constant(p.seam);
  const d = defineDialect({
    name: n, numberType: "f64", text: () => "",
    types: { v2: vector(2, "f64") },
    spaces: { s: { pure: true } },
    objects: { In: { label: "the inputs (inp)", members: {} }, Params: { label: "the params ($)", members: {} } },
    globals: { inp: "In", $: "Params" },
    targets: { js: { accepts: "*", compare: exact() } },
    slots: { k: { params: [], returns: "f64", space: "s" } },
    params: { object: "Params", name: "$" },
    state: { t: "f64", items: list(struct({ n: "f64" }), 4) },
    frames: { px: { dims: 2, note: "pixels" } },
    ports, inputs: { object: "In", name: "inp" },
  });
  const grammar = defineGrammar(d, {
    root: n, params: { slot: "param" },
    constructs: { [n]: { opens: [name()], slots: {
      param: { kind: "decl", args: [name("param"), data({ value: oneOf("number", "string"), "min?": "number", "max?": "number", "options?": "string[]" })], as: "params" },
      k: { kind: "decl", args: [lambda("k")] },
    } } },
  });
  const events = (side = {}) => Object.fromEntries(Object.entries(side).filter(([, p]) => p.seam.startsWith("Event")).map(([k]) => [k, 8]));
  defineRuntime(grammar, { clock: () => clock, init: () => ({ t: 0 }), step: (s) => s, events: { out: events(ports.out), in: events(ports.in) } });
  return grammar;
}

/** A producer `a` with output `o` and a consumer `b` with the params `depth` (a number) and `mode` (an enum), and input `i` when given. */
function parts(o, i, clock) {
  const A = tiny("prod", { out: { o } }, clock), B = tiny("cons", { in: i ? { i } : {}, out: { back: port("f64") } });
  return { a: A("a"), b: B("b").param("depth", { value: 0, min: 0, max: 9 }).param("mode", { value: "calm", options: ["calm", "wild"] }) };
}
const wired = (a, b, from, to, opts) => workbench("t").part(a).part(b).wire(from, to, opts).show(a);
const built = (w) => composedOf(w.build());

test("a param wire from a value output checks clean, is in the composed record, and the plan says when it applies", () => {
  const { a, b } = parts(port("f64"));
  const w = wired(a, b, a.out.o, b.param.depth);
  assert.deepEqual(check(w), []);
  assert.deepEqual(built(w).composed.wires, [{ from: "a.out.o", to: "b.param.depth", convert: [], rename: {}, delay: false, dropped: [] }]);
  assert.deepEqual(built(w).plan, ["a.out.o → b.param.depth: unchanged; sets the param between instants"]);
});

test("a loop through a part that steps is no cycle: a param wire applies between instants (no S115, no S117)", () => {
  const A = tiny("prod", { out: { o: port("f64") }, in: { i: port("f64", { default: 0 }) } }), B = tiny("cons", { out: { back: port("f64") } });
  const a = A("a"), b = B("b").param("depth", { value: 0 });
  assert.deepEqual(check(workbench("t").part(a).part(b).wire(b.out.back, a.in.i).wire(a.out.o, b.param.depth).show(a)), []);
});

test("a param wire's refusals name the param: one the part lacks is B003, options S102, a param as a producer B004", () => {
  const { a, b } = parts(port("f64"));
  const missing = check(wired(a, b, a.out.o, b.param.dpeth));
  assert.deepEqual(codes(missing), ["B003"]);
  assert.match(`${missing[0].message} ${missing[0].tip}`, /dpeth[\s\S]*depth/);
  const opt = check(wired(a, b, a.out.o, b.param.depth, { delay: true }));
  assert.deepEqual(codes(opt), ["S102"]);
  assert.match(opt[0].message, /a param wire takes no options/);
  // the param where the output goes and the output where the input goes: each side is the wrong kind of handle
  assert.deepEqual(codes(check(wired(a, b, b.param.depth, a.out.o))), ["B004", "B004"]);
});

test("a param wire's seam is checked against the param's declaration: an Event (S201), another kind (S201), a frame (S252), an enum it does not accept (S203)", () => {
  const into = (o, param = "depth") => { const p = parts(port(o)); return check(wired(p.a, p.b, p.a.out.o, p.b.param[param])); };
  const e = into("Event<{ n: f64 }>");
  assert.deepEqual(codes(e), ["S201"]);
  assert.match(e[0].message, /a param wire takes a value output, and a\.out\.o is an Event/);
  assert.deepEqual(codes(into("bool")), ["S201"]);
  assert.deepEqual(codes(into("f64@px")), ["S252"]);
  const d = into("str", "mode");
  assert.deepEqual(codes(d), ["S203"]);
  assert.match(formatDiagnostic(d[0]), /to: +b\.param\.mode +'calm' \| 'wild'/);
});

test("S117: a param wire from the part's own output, or a loop of param wires alone (a rebuild would feed the next)", () => {
  const { a, b } = parts(port("f64"));
  const self = check(workbench("t").part(a).part(b).wire(b.out.back, b.param.depth).show(a));
  assert.deepEqual(codes(self), ["S117"]);
  assert.match(self[0].message, /b\.out\.back feeds b\.param\.depth, a param of its own part/);
  const A = tiny("prod", { out: { o: port("f64") } }), B = tiny("cons", { out: { back: port("f64") } });
  const x = A("a").param("p", { value: 0 }), y = B("b").param("q", { value: 0 });
  const loop = check(workbench("t").part(x).part(y).wire(x.out.o, y.param.q).wire(y.out.back, x.param.p).show(x));
  assert.deepEqual(codes(loop), ["S117"]);
  assert.match(loop[0].message, /a → b → a/);
});

test("S118: a param wire fed from a tick-rate output is a warning (each change rebuilds); from a demand part, none", () => {
  const tick = parts(port("f64"), undefined, { tick: 1 / 30 });
  const w = wired(tick.a, tick.b, tick.a.out.o, tick.b.param.depth);
  const ds = check(w);
  assert.deepEqual(ds.map((d) => [d.code, d.severity]), [["S118", "warning"]]);
  assert.match(ds[0].message, /a ticks every 1\/30 s/);
  assert.ok(w.build(), "a warning does not stop a build");
  const demand = parts(port("f64"), undefined, DEMAND);
  assert.deepEqual(check(wired(demand.a, demand.b, demand.a.out.o, demand.b.param.depth)), []);
});

const record = "Event<{ n: f64, kind: 'coin' | 'key' }>";

test("a wire constant sets a consumer record field the producer lacks: literal data, in the record and the plan", () => {
  const { a, b } = parts(port("Event<{ n: f64 }>"), port(record));
  const w = wired(a, b, a.out.o, b.in.i, { set: { kind: "coin" } });
  assert.deepEqual(check(w), []);
  assert.deepEqual(built(w).composed.wires[0].set, { kind: "coin" });
  assert.deepEqual(built(w).plan, ["a.out.o → b.in.i: unchanged; sets kind = 'coin'"]);
  // with no set the field is S202, as before
  assert.deepEqual(codes(check(wired(a, b, a.out.o, b.in.i))), ["S202"]);
});

test("S207: a set field the consumer does not take, a value that does not fit its seam, a set on a wire with no record or into a list", () => {
  const { a, b } = parts(port("Event<{ n: f64 }>"), port(record));
  const miss = check(wired(a, b, a.out.o, b.in.i, { set: { knid: "coin", kind: "coin" } }));
  assert.deepEqual(codes(miss), ["S207"]);
  assert.match(miss[0].message, /the input's record takes no field 'knid'\. Did you mean 'kind'\?/);
  const bad = check(wired(a, b, a.out.o, b.in.i, { set: { kind: "gem" } }));
  assert.deepEqual(codes(bad), ["S207"]);
  assert.match(bad[0].message, /set: kind = 'gem' does not fit 'coin' \| 'key': it is not one of 'coin', 'key'/);
  const scalar = parts(port("f64"), port("f64", { default: 0 }));
  assert.deepEqual(codes(check(wired(scalar.a, scalar.b, scalar.a.out.o, scalar.b.in.i, { set: { n: 1 } }))), ["S207"]);
  const lists = parts(port("list<{ n: f64 }, 4>"), port("list<{ n: f64, m: f64 }, 4>", { default: [] }));
  const l = check(wired(lists.a, lists.b, lists.a.out.o, lists.b.in.i, { set: { m: 1 } }));
  assert.deepEqual(codes(l), ["S207"]);
  assert.match(l[0].message, /a list's items/);
});

test("S208: setting a field the producer also sends is an error, never an override; a set that is not an object is B004", () => {
  const { a, b } = parts(port(record), port(record));
  const ds = check(wired(a, b, a.out.o, b.in.i, { set: { kind: "coin" } }));
  assert.deepEqual(codes(ds), ["S208"]);
  assert.match(ds[0].message, /the output's record sends kind/);
  assert.deepEqual(codes(check(wired(a, b, a.out.o, b.in.i, { set: "coin" }))), ["B004"]);
});

after(spokenInItsOwnWords);
