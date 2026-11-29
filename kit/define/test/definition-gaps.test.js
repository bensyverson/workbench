// The four small holes in the Definition API (leaf YCX3zB): a check's error placed at a named call, an exclusive
// bound on a number, rest() that needs a value, and a Dialect with no lambdas and no run. Each is shown in a
// language that is not a workbench: a document of boxes.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, DefinitionError, name, ref, data, rest, opt, lambda } from "../index.js";

const lineHere = () => Number([...(new Error().stack ?? "").matchAll(/definition-gaps\.test\.js:(\d+)/g)][1]?.[1]);

/** A Dialect with nothing but a name: the boxes language has no lambdas and no run. */
const boxes = () => defineDialect({ name: "boxes" });

/** @param {any[]} ds */
const codes = (ds) => ds.map((d) => d.code);

/** @param {Record<string, any>} constructs */
const refusedGrammar = (constructs) => {
  try { defineGrammar(boxes(), { root: "doc", constructs }); } catch (e) { assert.ok(e instanceof DefinitionError); return e.diagnostics; }
  return [];
};

// ---- 4. a data-only Dialect ----

test("a Dialect with only a name builds, and a Program in it builds", () => {
  const d = boxes();
  assert.equal(d.name, "boxes");
  const g = defineGrammar(d, { root: "doc", constructs: { doc: { opens: [name()], slots: { box: { kind: "decl", args: [name("box"), data("string")] } } } } });
  const p = g("page").box("a", "first").box("b", "second");
  assert.deepEqual(codes(p.check()), []);
  assert.deepEqual(p.build().box, { a: "first", b: "second" });
});

test("a data-only Dialect's text view is empty, since it has no screen and no state", () => {
  assert.equal(boxes().text(undefined), "");
});

test("a Dialect with slots still needs its numberType, spaces and targets (D001), and text is D020 beside slots or a state", () => {
  const slots = { k: { params: [], returns: "f64", space: "s" } };
  assert.throws(() => defineDialect({ name: "t", slots }), (e) => e instanceof DefinitionError && e.diagnostics.some((d) => d.code === "D001" && /spaces/.test(d.message)) && e.diagnostics.some((d) => d.code === "D001" && /targets/.test(d.message)) && e.diagnostics.some((d) => d.code === "D001" && /numberType/.test(d.message)));
  assert.throws(() => defineDialect({ name: "t", numberType: "f64", spaces: { s: { pure: true } }, targets: {}, slots }), (e) => e instanceof DefinitionError && e.diagnostics.some((d) => d.code === "D020"));
  assert.throws(() => defineDialect({ name: "t", state: { n: "f64" } }), (e) => e instanceof DefinitionError && e.diagnostics.some((d) => d.code === "D020"));
});

test("a lambda in a data-only language is D009: the Dialect declares no slot convention", () => {
  const ds = refusedGrammar({ doc: { opens: [name()], slots: { f: { kind: "decl", args: [lambda("k")] } } } });
  assert.deepEqual(codes(ds), ["D009"]);
});

// ---- 2. an exclusive bound ----

const sized = () => defineGrammar(boxes(), { root: "doc", constructs: { doc: { opens: [name()], slots: {
  scale: { kind: "decl", args: [data("number", { above: 0 })], once: true },
  share: { kind: "decl", args: [data("number", { above: 0, below: 1 })] },
  cap: { kind: "decl", args: [data("number", { min: 0, below: 10 })] },
} } } });

test("above and below are exclusive: a value inside builds, the bound itself is B004 naming it", () => {
  assert.deepEqual(codes(sized()("p").scale(0.001).share(0.5).cap(0).check()), []);
  const at = sized()("p").scale(0).check();
  assert.deepEqual(codes(at), ["B004"]);
  assert.match(at[0].message, /argument 1: 0 is not above 0/);
  assert.match(at[0].tip, /above 0/);
  const high = sized()("p").share(1).check();
  assert.match(high[0].message, /1 is not below 1/);
  assert.match(sized()("p").scale(-3).check()[0].message, /-3 is not above 0/);
  assert.match(sized()("p").cap(10).check()[0].message, /10 is not below 10/);
});

test("min with below mix: min stays inclusive", () => {
  assert.deepEqual(codes(sized()("p").cap(0).check()), []);
  assert.match(sized()("p").cap(-1).check()[0].message, /-1 is below its min, 0/);
});

test("above and below are numbers, on a number shape only, and may not leave nothing between them (D011)", () => {
  const msgs = (/** @type {unknown} */ spec) => refusedGrammar({ doc: { opens: [name()], slots: { s: { kind: "decl", args: [spec] } } } });
  assert.deepEqual(codes(msgs(data("number", { above: "0" }))), ["D011"]);
  assert.deepEqual(codes(msgs(data("string", { above: 0 }))), ["D011"]);
  const empty = msgs(data("number", { above: 5, below: 5 }));
  assert.deepEqual(codes(empty), ["D011"]);
  assert.match(empty[0].message, /above 5/);
  assert.deepEqual(codes(msgs(data("number", { min: 3, below: 3 }))), ["D011"]);
  assert.deepEqual(codes(msgs(data("number", { above: 0, max: 0 }))), ["D011"]);
  assert.deepEqual(msgs(data("number", { above: 0, below: 1 })), []);
});

test("an exclusive bound works inside a shape", () => {
  const g = defineGrammar(boxes(), { root: "doc", constructs: { doc: { opens: [name()], slots: { size: { kind: "decl", args: [data({ w: data("number", { above: 0 }), h: data("number", { above: 0 }) })] } } } } });
  assert.deepEqual(codes(g("p").size({ w: 1, h: 2 }).check()), []);
  const ds = g("p").size({ w: 1, h: 0 }).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /key 'h': 0 is not above 0/);
});

// ---- 3. rest() that needs a value ----

const placed = () => defineGrammar(boxes(), { root: "doc", constructs: { doc: { opens: [name()], slots: {
  box: { kind: "decl", args: [name("box")] },
  row: { kind: "decl", args: [name("row"), rest(ref("box"), { min: 1 })] },
  note: { kind: "decl", args: [rest(data("string"))] },
  pair: { kind: "decl", args: [opt(data("string")), rest(data("number"), { min: 2 })] },
} } } });

test("rest(spec, { min: 1 }) refuses no values with B004 saying how many and what to write", () => {
  const ds = placed()("p").box("a").row("r").check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /at least 1/);
  assert.match(ds[0].tip, /at least 1/);
});

test("one value, or more, is accepted; a plain rest() still takes none", () => {
  assert.deepEqual(codes(placed()("p").box("a").box("b").row("r", "a").row("s", "a", "b").note().check()), []);
});

test("min is a count of values: two are needed, one is refused, and the refs still resolve", () => {
  assert.deepEqual(codes(placed()("p").pair("x", 1, 2).check()), []);
  assert.match(placed()("p").pair("x", 1).check()[0].message, /at least 2.*got 1/);
  assert.deepEqual(codes(placed()("p").box("a").row("r", "zz").check()), ["B003"]);
});

test("the rest's min must be a positive whole number, and only rest takes it (D011)", () => {
  const bad = (/** @type {unknown} */ spec) => refusedGrammar({ doc: { opens: [name()], slots: { s: { kind: "decl", args: [spec] } } } });
  assert.deepEqual(codes(bad(rest(data("string"), { min: 0 }))), ["D011"]);
  assert.deepEqual(codes(bad(rest(data("string"), { min: 1.5 }))), ["D011"]);
  assert.deepEqual(codes(bad(rest(data("string"), { min: "1" }))), ["D011"]);
  assert.deepEqual(bad(rest(data("string"), { min: 1 })), []);
});

// ---- 1. an error placed at a call ----

const placeGrammar = () => defineGrammar(boxes(), { root: "doc", constructs: {
  doc: {
    opens: [name()],
    slots: {
      box: { kind: "decl", args: [name("box"), data("string")] },
      put: { kind: "decl", args: [ref("box")] },
    },
    check(record, ctx) {
      const put = new Set(record.put);
      for (const n of Object.keys(record.box)) if (!put.has(n)) ctx.error("E101", `box '${n}' is placed nowhere`, { at: { slot: "box", name: n }, tip: `add .put("${n}")` });
    },
  },
} });

test("a root check's error lands on the named call's line, not the Program's opening line", () => {
  const open = lineHere() + 1;
  const p = placeGrammar()("page")
    .box("a", "first")
    .box("b", "second")
    .put("a");
  const ds = p.check();
  assert.deepEqual(codes(ds), ["E101"]);
  assert.match(ds[0].message, /box 'b'/);
  assert.equal(/** @type {any} */ (ds[0]).loc.start.line, open + 2, "the line of .box(\"b\", …), not the opening");
  assert.equal(ds[0].tip, 'add .put("b")');
});

test("without at, the error stays on the Program's opening line, as before", () => {
  const g = defineGrammar(boxes(), { root: "doc", constructs: { doc: { opens: [name()], slots: { box: { kind: "decl", args: [name("box")] } }, check(_r, ctx) { ctx.error("E102", "no boxes"); } } } });
  const open = lineHere() + 1;
  const ds = g("page")
    .box("a").check();
  assert.equal(/** @type {any} */ (ds[0]).loc.start.line, open);
});

test("at names a call by index when the slot has no name(), and a child construct's check may place its own calls", () => {
  const g = defineGrammar(boxes(), { root: "doc", constructs: {
    doc: { opens: [name()] },
    row: { parent: "doc", opens: [name()], slots: { cell: { kind: "decl", args: [data("number")] } },
      check(record, ctx) { record.cell.forEach((/** @type {number} */ v, /** @type {number} */ i) => { if (v < 0) ctx.error("E103", `cell ${i} is negative`, { at: { slot: "cell", index: i } }); }); } },
  } });
  const open = lineHere() + 1;
  const ds = g("page").row("r")
    .cell(1)
    .cell(-1)
    .cell(2).check();
  assert.equal(/** @type {any} */ (ds[0]).loc.start.line, open + 2);
});

test("an at that names no call is a mistake in the check, thrown", () => {
  const g = defineGrammar(boxes(), { root: "doc", constructs: { doc: { opens: [name()], slots: { box: { kind: "decl", args: [name("box")] } },
    check(_r, ctx) { ctx.error("E104", "x", { at: { slot: "box", name: "nope" } }); } } } });
  assert.throws(() => g("p").box("a").check(), /E104.*box.*nope|no \.box call named 'nope'/);
});

test("a slot's own check may place its error at another call of its Program too", () => {
  const g = defineGrammar(boxes(), { root: "doc", constructs: { doc: { opens: [name()], slots: {
    box: { kind: "decl", args: [name("box")] },
    put: { kind: "decl", args: [data("string")], check(call, ctx) { if (call.args[0] === "bad") ctx.error("E105", "no", { at: { slot: "box", name: "a" } }); } },
  } } } });
  const open = lineHere() + 1;
  const ds = g("p")
    .box("a")
    .put("bad").check();
  assert.equal(/** @type {any} */ (ds[0]).loc.start.line, open + 1);
});
