// The review of commit 752c7d7 (a check's `at`, exclusive bounds, rest's min, data-only Dialects): the probes of its
// findings, and of the paths a value takes other than the builder call. The language is a page layout (columns and
// text flows) and a sequencer: neither is a founding workbench.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, defineUI, DefinitionError, name, ref, data, rest, opt, run, siteOf } from "../index.js";

const lineHere = () => Number([...(new Error().stack ?? "").matchAll(/definition-gaps-review\.test\.js:(\d+)/g)][1]?.[1]);
const layout = () => defineDialect({ name: "layout" });
/** @param {any[]} ds */
const codes = (ds) => ds.map((d) => d.code);
/** @param {any} spec @returns {any[]} */
const refused = (spec) => {
  try { defineGrammar(layout(), { root: "doc", constructs: { doc: { opens: [name()], slots: { s: { kind: "decl", args: [spec] } } } } }); } catch (e) { assert.ok(e instanceof DefinitionError); return e.diagnostics; }
  return [];
};

const page = () => defineGrammar(layout(), { root: "doc", constructs: { doc: { opens: [name()], slots: {
  gutter: { kind: "decl", args: [data("number", { above: 0 })], once: true },
  col: { kind: "decl", args: [name("col"), data({ w: data("number", { above: 0, below: 100 }) })] },
  flow: { kind: "decl", args: [name("flow"), rest(ref("col"), { min: 1 })] },
} } } });
const pageProgram = () => page()("page").gutter(4).col("a", { w: 50 }).col("b", { w: 20 }).flow("body", "a", "b");

// ---- exclusive bounds: every path but the builder call ----

test("whole with an exclusive bound that leaves no whole number is D011, as whole with min and max is", () => {
  assert.deepEqual(codes(refused(data("number", { above: 0, below: 1, whole: true }))), ["D011"]);
  assert.deepEqual(codes(refused(data("number", { min: 0.5, below: 1, whole: true }))), ["D011"]);
  assert.deepEqual(codes(refused(data("number", { above: 0, max: 0.5, whole: true }))), ["D011"]);
  assert.deepEqual(codes(refused(data("number", { above: 1, below: 2, whole: true }))), ["D011"]);
  assert.match(refused(data("number", { above: 0, below: 1, whole: true }))[0].message, /no whole number lies between its above 0 and its below 1/);
  // what must still work: a whole number does fit
  assert.deepEqual(refused(data("number", { above: 0, below: 2, whole: true })), []);
  assert.deepEqual(refused(data("number", { min: 1, below: 2, whole: true })), []);
  assert.deepEqual(refused(data("number", { above: 0, max: 1, whole: true })), []);
  assert.deepEqual(refused(data("number", { above: 0, whole: true })), []);
  assert.deepEqual(refused(data("number", { above: -1.5, below: -0.5, whole: true })), []);
  // one mistake, one D011: an empty range is not also said to hold no whole number
  assert.equal(refused(data("number", { above: 5, below: 5, whole: true })).length, 1);
  assert.equal(refused(data("number", { min: 0.2, max: 0.8, whole: true })).length, 1);
});

test("an argument override is held to above and below, at an argument and inside a shape", () => {
  assert.deepEqual(codes(run(pageProgram).diagnostics), []);
  const onBound = run(pageProgram, { args: { "page.gutter:0": 0 } });
  assert.equal(onBound.record, null);
  assert.match(onBound.diagnostics[0].message, /override of page\.gutter:0.*0 is not above 0/);
  const inShape = run(pageProgram, { args: { "page.col#0:1.w": 100 } });
  assert.equal(inShape.record, null);
  assert.match(inShape.diagnostics[0].message, /100 is not below 100/);
  assert.equal(run(pageProgram, { args: { "page.col#0:1.w": 99.5 } }).record?.col.a.w, 99.5);
});

test("an override cannot take a rest below its min, and its refs still resolve", () => {
  assert.throws(() => run(pageProgram, { args: { "page.flow#0:3": "a" } }), TypeError);
  assert.deepEqual(codes(run(pageProgram, { args: { "page.flow#0:1": "zz" } }).diagnostics), ["B003"]);
});

test("a site reports an argument's exclusive bounds", { skip: "issue aMskEQ: siteOf's boundsAt (sites.js) reports min, max and whole only, so a Grip on data(\"number\", { above: 0 }) has no range and drags past the bound into refused previews" }, () => {
  const { record } = run(pageProgram);
  const site = /** @type {any} */ (siteOf(/** @type {any} */ (record), "arg.page.gutter:0"));
  assert.equal(site.above, 0);
  const w = /** @type {any} */ (siteOf(/** @type {any} */ (record), "arg.page.col#0:1.w"));
  assert.equal(w.above, 0);
  assert.equal(w.below, 100);
});

// ---- a sequencer: a data-only Dialect with params ----

const song = () => defineGrammar(defineDialect({ name: "seq", objects: { Params: { members: {} } }, params: { object: "Params", name: "$" } }), { root: "song", params: { slot: "param" }, constructs: { song: { opens: [name()], slots: {
  param: { kind: "decl", args: [name("param"), data({ value: data("number", { above: 0 }), "min?": "number", "max?": "number" })], as: "params" },
  step: { kind: "decl", args: [name("step"), data("number", { above: 0 })] },
  pattern: { kind: "decl", args: [name("pattern"), rest(ref("step"), { min: 1 })] },
} } } });

test("a data-only Dialect takes params, and a param's value read into a bounded argument is held to the bound", () => {
  const g = song();
  const program = (/** @type {any} */ $) => g("s").param("tempo", { value: 120 }).step("a", $.tempo).pattern("p", "a");
  assert.equal(run(program).record?.step.a, 120);
  const zero = run(program, { values: { tempo: 0 } });
  assert.equal(zero.record, null);
  assert.match(zero.diagnostics[0].message, /0 is not above 0/);
});

test("a host's param value is held to the Grammar's bound on the declaration's value", { skip: "issue chw5oV (older than 752c7d7): run(fn, { values }) holds a value to the declaration's own min, max and options (misfit), not to the Grammar's shape of `value`, so data(\"number\", { above: 0 }) there (min: 1 as well) binds the text and not the host" }, () => {
  const g = song();
  const r = run(() => g("s").param("tempo", { value: 120 }), { values: { tempo: 0 } });
  assert.equal(r.record, null);
});

// ---- a data-only Dialect given to what takes a Dialect ----

test("a data-only Program with units lowers with kit diagnostics only, and its environment answers a slot it lacks in words", () => {
  const d = layout();
  const g = defineGrammar(d, { root: "doc", constructs: { doc: { opens: [name()], slots: { fn: { kind: "unit", unit: "fn" }, k: { kind: "unit", unit: "const" }, box: { kind: "decl", args: [name("box")] } } } } });
  const record = g("p").box("a").k("gap", "4").fn("twice", (/** @type {number} */ x) => x * 2).build();
  const lowered = g.lower(record);
  assert.deepEqual(lowered.lambdas, []);
  assert.ok(lowered.diagnostics.every((/** @type {any} */ x) => /^[A-Z]\d{3}$/.test(x.code)));
  assert.equal(typeof (/** @type {any} */ (d.environment({}))).slot({ kind: "k", id: "x", key: "x" }), "string");
  assert.deepEqual(d.targets, {});
});

test("a Dialect with a state and a text but no slots needs no numberType, spaces or targets, and its UI lambdas run", () => {
  const d = defineDialect({ name: "sheet", state: { n: "f64" }, text: (/** @type {{ n: number }} */ s) => `n=${s.n}` });
  const g = defineGrammar(d, { root: "doc", constructs: { doc: { opens: [name()], slots: { box: { kind: "decl", args: [name("box")] } } } } });
  const record = g("p").box("a").build();
  const ui = defineUI(g, { tiles: { t: { title: "T", place: { splitBelow: "stage" }, body: [{ kind: "stat", label: "n", value: (/** @type {{ n: number }} */ s) => s.n * 2 }] } } });
  assert.deepEqual(ui.lower(record).diagnostics, []);
  assert.equal(/** @type {any} */ (ui.compile(record).evaluate({ n: 2 }, {})).tiles[0].body[0].value, 4);
  assert.equal(d.text({ n: 2 }), "n=2");
});

test("a malformed slots, numberType, spaces, targets or text is still refused in a Dialect with no lambdas", () => {
  for (const bad of [{ slots: null }, { slots: [] }, { numberType: null }, { spaces: null }, { targets: null }, { text: null }]) {
    assert.throws(() => defineDialect(/** @type {any} */ ({ name: "x", ...bad })), DefinitionError, JSON.stringify(bad));
  }
});

// ---- a check's at ----

const boxed = (/** @type {(record: any, ctx: any) => void} */ check) => defineGrammar(layout(), { root: "doc", constructs: {
  doc: { opens: [name()], slots: { box: { kind: "decl", args: [name("box"), opt(data("string"))] }, note: { kind: "decl", args: [data("string")] } }, check },
  row: { parent: "doc", opens: [name()], slots: { cell: { kind: "decl", args: [data("number")] } } },
} });
const everyBox = (/** @type {any} */ record, /** @type {any} */ ctx) => { for (const n of Object.keys(record.box)) ctx.error("E100", `box '${n}' is placed nowhere`, { at: { slot: "box", name: n } }); };

test("a check that places an error at each name of its record does not throw when the Program's call gave no name", () => {
  // the record keys a refused call by what it was given (5, nothing), so `name` finds the call by its record key
  const open = lineHere() + 1;
  const number = boxed(everyBox)("p")
    .box(5).check();
  assert.deepEqual(codes(number), ["B004", "E100"]);
  assert.equal(number[1].loc.start.line, open + 1);
  assert.deepEqual(codes(boxed(everyBox)("p").box().check()), ["B004", "E100"]);
  // what must still work: a name no call has is the check's mistake, thrown
  assert.throws(() => boxed((_r, ctx) => ctx.error("E100", "x", { at: { slot: "box", name: "nope" } }))("p").box("a").check(), /no \.box call named 'nope'/);
});

test("an at that is not { slot, … } throws saying what at takes, not a TypeError from inside the kit", () => {
  for (const at of [null, "box", {}, { name: "a" }, { slot: 5 }]) {
    assert.throws(() => boxed((_r, ctx) => ctx.error("E100", "x", { at }))("p").box("a").check(), (e) => e instanceof Error && !(e instanceof TypeError) && /E100: ctx\.error's at must be \{ slot, name \| index \}/.test(e.message), JSON.stringify(at));
  }
  // what must still work
  assert.deepEqual(codes(boxed((_r, ctx) => ctx.error("E100", "x", { at: { slot: "box" } }))("p").box("a").check()), ["E100"]);
  assert.deepEqual(codes(boxed((_r, ctx) => ctx.error("E100", "x", { at: { slot: "note", index: 1 } }))("p").note("a").note("b").check()), ["E100"]);
});

test("at lands on the right line for a once slot, a duplicate name's first call, a second instance and under an override", () => {
  const g = defineGrammar(layout(), { root: "doc", constructs: {
    doc: { opens: [name()], slots: { title: { kind: "decl", args: [data("string")], once: true }, box: { kind: "decl", args: [name("box")] } }, check(_r, ctx) { ctx.error("E100", "t", { at: { slot: "title" } }); ctx.error("E101", "b", { at: { slot: "box", name: "a" } }); } },
    row: { parent: "doc", opens: [name()], slots: { cell: { kind: "decl", args: [data("number")] } }, check(r, ctx) { if (r.name === "two") ctx.error("E102", "c", { at: { slot: "cell", index: 0 } }); } },
  } });
  const open = lineHere() + 1;
  const made = run(() => { const p = g("p")
    .box("a")
    .box("a")
    .title("T");
  p.row("one").cell(1);
  p.row("two")
    .cell(2);
  return p; }, { args: { "p.title:0": "U" } });
  const line = (/** @type {string} */ code) => made.diagnostics.find((d) => d.code === code)?.loc?.start.line;
  assert.equal(line("E100"), open + 3);
  assert.equal(line("E101"), open + 1);
  assert.equal(line("E102"), open + 6);
});

test("the root's check places an error at a child construct's call", { skip: "issue Tk1SYP: at reads only the calls of the instance the check belongs to, so a root check that finds a fault in a row's cell cannot point at it (it throws: no .cell call); at has no way to name a child instance" }, () => {
  const g = boxed((record, ctx) => { if (record.row[0].cell[0] < 0) ctx.error("E100", "negative", { at: { slot: "cell", index: 0 } }); });
  const p = g("p");
  const open = lineHere() + 1;
  p.row("r")
    .cell(-1);
  assert.equal(/** @type {any} */ (p.check()[0]).loc.start.line, open + 1);
});
