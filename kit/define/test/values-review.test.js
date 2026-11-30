// Review probes of commit 5f2922a (a Program and a handle as argument values, ctx.programs, a file of several
// Programs), and the tests of their fixes. Each asserts what the contract says.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run, defineGrammar, defineUI, name, data, program } from "../index.js";
import { tone, drum, router } from "../fixtures/holders.js";

/** @param {Array<{ code: string }>} ds */
const codes = (ds) => ds.map((d) => d.code);

/** A tone Program named `n`. @param {string} n @returns {any} */
const toneOf = (n) => /** @type {any} */ (tone()(n)).voice("a", { ratio: 2 });
/** @param {string} [n] @returns {any} */
const kitOf = (n = "kit") => /** @type {any} */ (drum()(n)).pad("kick", { tune: 1 });
/** A router Program. @param {string} [n] @param {Parameters<typeof router>[0]} [checks] @returns {any} */
const mixOf = (n = "mix", checks = {}) => router(checks)(n);
/** The router's Dialect under `.instrument` and these slots. @param {Record<string, any>} slots @returns {any} */
const holder = (slots) => defineGrammar(router().dialect, { root: "router", params: { slot: "param" }, constructs: { router: { opens: [name()], slots: { param: { kind: "decl", args: [name("param"), data({ value: "number" })], as: "params" }, instrument: { kind: "decl", args: [program("instrument")] }, ...slots } } } });

// 1: a Program refused at its hand-over

test("run: a Program of the wrong Dialect handed to program(ns, { dialect }) is B004 naming both, not B020", () => {
  const d = drum(), r = router();
  const built = run(() => {
    const kit = /** @type {any} */ (d("kit")).pad("kick", { tune: 1 });
    return /** @type {any} */ (r("mix")).lead(kit);
  });
  assert.equal(built.record, null);
  assert.ok(codes(built.diagnostics).includes("B004"), `got ${codes(built.diagnostics)}: ${built.diagnostics[0]?.message}`);
  assert.ok(!codes(built.diagnostics).includes("B020"), "it was handed over: B020 says it never was");
  assert.match(built.diagnostics[0].message, /drum.*tone/);
  const taken = run(() => mixOf().lead(toneOf("lead")));
  assert.deepEqual(taken.diagnostics, []);
  assert.deepEqual(Object.keys(taken.programs), ["lead"]);
});

test("run: a second Program of a name already held is B002, not B020; two names are both taken", () => {
  assert.deepEqual(codes(run(() => mixOf().instrument(toneOf("a")).instrument(kitOf("a"))).diagnostics), ["B002"]);
  assert.deepEqual(run(() => mixOf().instrument(toneOf("a")).instrument(kitOf())).diagnostics, []);
});

test("run: a held Program whose name is not an identifier is B004, not B020", () => {
  const refused = run(() => mixOf().instrument(toneOf("my lead")));
  assert.deepEqual(codes(refused.diagnostics), ["B004"]);
  assert.match(refused.diagnostics[0].message, /'my lead' is not a name/);
  assert.deepEqual(run(() => mixOf().instrument(toneOf("my_lead"))).diagnostics, []);
});

test("run: a stray that holds itself shows that refusal beside its B020", () => {
  const refused = run(() => { const a = mixOf("a"); a.instrument(a); return mixOf().tempo(1); });
  assert.deepEqual(codes(refused.diagnostics), ["B004", "B020"]);
  assert.match(refused.diagnostics[0].message, /cannot hold itself/);
  assert.deepEqual(run(() => mixOf().instrument(mixOf("a").tempo(2)).tempo(1)).diagnostics, []);
});

test("run: a Program handed to a once slot called twice is B006, not B020", () => {
  const h = holder({ one: { kind: "decl", args: [program("instrument")], once: true } });
  assert.deepEqual(codes(run(() => h("mix").one(toneOf("a")).one(toneOf("b"))).diagnostics), ["B006"]);
  assert.deepEqual(run(() => h("mix").one(toneOf("a"))).diagnostics, []);
});

test("run: what a refused Program holds was handed over too, and is not B020", () => {
  assert.deepEqual(codes(run(() => mixOf().lead(mixOf("inner").instrument(toneOf("a")))).diagnostics), ["B004"]);
});

test("run: an override of a refused Program's call leaves the refusal to be seen", () => {
  const args = { "kit.pad#0:1.tune": 2 };
  assert.deepEqual(codes(run(() => mixOf().lead(kitOf()), { args }).diagnostics), ["B004"]);
  assert.deepEqual(run(() => mixOf().instrument(kitOf()), { args }).diagnostics, []);
  assert.throws(() => run(() => mixOf().lead(toneOf("a")), { args }), /no call of the Program/);
});

test("run: a Program passed where data goes shows that refusal beside its B020", () => {
  assert.deepEqual(codes(run(() => mixOf().tempo(kitOf())).diagnostics), ["B004", "B020"]);
});

// 2: strays that hold each other

/** @param {Array<{ message: string }>} ds */
const named = (ds) => ds.map((d) => /opens router '([^']*)'/.exec(d.message)?.[1]);

test("run: two Programs that hold each other and are not the returned one are refused, not dropped", () => {
  const r = router();
  const built = run(() => {
    const a = /** @type {any} */ (r("a")), b = /** @type {any} */ (r("b"));
    a.instrument(b);
    b.instrument(a);
    return /** @type {any} */ (r("mix")).tempo(1);
  });
  assert.equal(built.record, null, "a file whose strays hold each other built as if they were not there");
  assert.ok(built.diagnostics.length > 0);
});

test("run: each member of a ring of strays is B020, and what only a ring holds is not said", () => {
  const refused = run(() => {
    const a = mixOf("a"), b = mixOf("b");
    a.instrument(b);
    b.instrument(a).instrument(mixOf("c").tempo(1));
    return mixOf().tempo(1);
  });
  assert.deepEqual(codes(refused.diagnostics), ["B020", "B020"]);
  assert.deepEqual(named(refused.diagnostics), ["a", "b"]);
  assert.match(refused.diagnostics[0].message, /hold each other/);
});

test("run: of a chain of strays only the one nothing holds is B020; the same chain held by the returned Program builds", () => {
  const chain = () => mixOf("a").instrument(mixOf("b").tempo(1));
  const refused = run(() => { chain(); return mixOf().tempo(1); });
  assert.deepEqual(codes(refused.diagnostics), ["B020"]);
  assert.deepEqual(named(refused.diagnostics), ["a"]);
  const built = run(() => mixOf().instrument(chain()));
  assert.deepEqual(built.diagnostics, []);
  assert.deepEqual(Object.keys(built.programs), ["a", "b"]);
});

test("run: strays that only offered each other, each refused, are not dropped", () => {
  const refused = run(() => {
    const a = mixOf("a"), b = mixOf("b");
    a.lead(b);
    b.lead(a);
    return mixOf().tempo(1);
  });
  assert.equal(refused.record, null);
  assert.deepEqual(codes(refused.diagnostics), ["B004", "B004", "B020", "B020"]);
});

// 3: nothing behind ctx.programs can be reached or written

test("ctx.programs: a property descriptor does not give the data behind the strict view", () => {
  const t = tone();
  /** @type {any} */
  let seen;
  const spoil = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => {
    const raw = Object.getOwnPropertyDescriptor(ctx.programs.lead.in, "gain")?.value;
    try { seen = { missing: raw.nope }; raw.note = "changed"; } catch { seen = "refused"; }
  } });
  const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
  /** @type {any} */ (spoil("mix")).instrument(lead).check();
  /** @type {any} */
  let note;
  const reader = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => { note = ctx.programs.other.in.gain.note; } });
  const other = /** @type {any} */ (t("other")).voice("a", { ratio: 2 });
  /** @type {any} */ (reader("mix2")).instrument(other).check();
  assert.equal(note, "the output level", "one check's write reached another holder's check of another Program");
  assert.equal(seen, "refused", "a read by a missing name answered undefined through the descriptor's value");
});

test("ctx.programs: what a descriptor or a listing gives is the same view, and nothing in it takes a change", () => {
  /** @type {Record<string, boolean>} */
  const changed = {};
  /** @type {any} */
  let read;
  const lead = toneOf("lead").param("cut", { value: 1 });
  const r = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => {
    const part = ctx.programs.lead;
    const port = Object.getOwnPropertyDescriptor(part.in, "note")?.value;
    read = { note: port.note, fields: Object.keys(port.fields), same: port === part.in.note, listed: Object.values(part.in)[0] === part.in.note };
    const targets = { programs: ctx.programs, part, side: part.in, port, fields: port.fields, field: port.fields.at, options: ctx.programs.kit.in.hit.fields.pad.options, frame: part.frame.hz, param: part.param.cut, view: part.view };
    for (const [k, o] of Object.entries(targets)) {
      changed[k] = Reflect.set(o, "added", 1) || Reflect.defineProperty(o, "added", { value: 1 }) || (Object.keys(o).length > 0 && Reflect.deleteProperty(o, Object.keys(o)[0])) || Reflect.setPrototypeOf(o, { added: 1 });
    }
  } });
  assert.deepEqual(codes(/** @type {any} */ (r("mix")).instrument(lead).instrument(kitOf()).check()), []);
  assert.deepEqual(read, { note: "one note to sound", fields: ["pitch", "velocity", "at"], same: true, listed: true });
  assert.deepEqual(changed, Object.fromEntries(["programs", "part", "side", "port", "fields", "field", "options", "frame", "param", "view"].map((k) => [k, false])));
});

// 4: the names a runtime probes

test("ctx.programs: a missing name that Object.prototype has is refused (D037), not undefined", () => {
  const t = tone();
  /** @type {any} */
  let got = "not read";
  const r = router({ check: (/** @type {any} */ _r, /** @type {any} */ ctx) => { got = ctx.programs.lead.in.constructor; } });
  const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
  const ds = /** @type {any} */ (r("mix")).instrument(lead).check();
  assert.deepEqual(codes(ds), ["D037"], `the read answered ${String(got)}`);
});

for (const probe of ["toString", "valueOf", "inspect", "nodeType", "asymmetricMatch", "$$typeof"]) {
  test(`ctx.programs: a missing '${probe}' is refused (D037)`, () => {
    const checks = { check: (/** @type {any} */ _r, /** @type {any} */ ctx) => { void ctx.programs.lead.in[probe]; } };
    assert.deepEqual(codes(mixOf("mix", checks).instrument(toneOf("lead")).check()), ["D037"]);
  });
}

test("ctx.programs: then and toJSON, which a runtime probes unasked, answer undefined; a member of such a name is read", () => {
  /** @type {any} */
  let got;
  const checks = { check: (/** @type {any} */ _r, /** @type {any} */ ctx) => {
    const part = ctx.programs.lead;
    got = [part.then, part.in.toJSON, part.param.constructor.value, JSON.parse(JSON.stringify(part)).name];
  } };
  assert.deepEqual(codes(mixOf("mix", checks).instrument(toneOf("lead").param("constructor", { value: 3 })).check()), []);
  assert.deepEqual(got, [undefined, undefined, 3, "lead"]);
});

// 5: a slot's check runs on the held Programs as they are analyzed, and on its own Program as of its call

test("a slot's check reads a param the held Program declares after it was handed over, as the root's check does", () => {
  const t = tone();
  const r = router({ tap: (/** @type {any} */ _c, /** @type {any} */ ctx) => { void ctx.programs.lead.param.cutoff; } });
  const lead = /** @type {any} */ (t("lead")).voice("a", { ratio: 2 });
  const mix = /** @type {any} */ (r("mix")).instrument(lead).tap(lead.out.level);
  lead.param("cutoff", { value: 1 });
  assert.deepEqual(codes(mix.check()), []);
});

test("a slot's check still refuses a value that does not fit, once however often the Program is checked", () => {
  const r = router({ tap: (/** @type {any} */ _c, /** @type {any} */ ctx) => { if (ctx.programs.lead.param.cutoff.value > 1) ctx.error("E001", "too high"); } });
  for (const [value, want] of /** @type {Array<[number, string[]]>} */ ([[1, []], [2, ["E001"]]])) {
    const lead = toneOf("lead");
    const mix = /** @type {any} */ (r("mix")).instrument(lead).tap(lead.out.level);
    lead.param("cutoff", { value });
    assert.deepEqual(codes(mix.check()), want);
    assert.deepEqual(codes(mix.check()), want);
  }
});

test("a slot's check run later sees its own Program as of its call: the record, ctx.nodes and ctx.error's at", () => {
  /** @type {any[]} */
  const seen = [];
  const h = holder({ step: { kind: "decl", args: [data({ n: "number" })], check: (/** @type {any} */ c, /** @type {any} */ ctx) => {
    const calls = ctx.program.step.length;
    let later = "placed";
    try { ctx.error("E001", "x", { at: { slot: "step", index: calls } }); } catch { later = "no call"; }
    seen.push({ n: c.args[0].n, calls, later });
  } } });
  const mix = h("mix").instrument(toneOf("lead")).step({ n: 1 }).step({ n: 2 });
  assert.deepEqual(seen, [], "run when the Program is checked, not at the call");
  assert.deepEqual(codes(mix.check()), []);
  assert.deepEqual(seen, [{ n: 1, calls: 1, later: "no call" }, { n: 2, calls: 2, later: "no call" }]);
});

test("a slot's check made while nothing is held runs at its call, as before", () => {
  let ran = 0;
  const h = holder({ step: { kind: "decl", args: [data("number")], check: () => { ran++; } } });
  const mix = h("mix").step(1);
  assert.equal(ran, 1);
  mix.instrument(toneOf("lead")).step(2);
  assert.equal(ran, 1);
});

test("no slot's check runs while a held Program did not build", () => {
  let ran = 0;
  const r = router({ tap: () => { ran++; } });
  const bad = /** @type {any} */ (tone()("lead")).voice("a", { ratio: -1 });
  assert.ok(codes(/** @type {any} */ (r("mix")).instrument(bad).tap(bad.out.level).check()).length > 0);
  assert.equal(ran, 0);
});

test("a slot's check on the param slot refuses a declaration once, and the declaration is still held to itself", () => {
  const h = holder({ param: { kind: "decl", args: [name("param"), data({ value: "number", max: "number" })], as: "params", check: (/** @type {any} */ c, /** @type {any} */ ctx) => { if (c.args[1].value > c.args[1].max) ctx.error("E001", "over"); } } });
  assert.deepEqual(codes(h("mix").instrument(toneOf("a")).param("k", { value: 2, max: 1 }).check()), ["E001"]);
  assert.deepEqual(codes(h("mix").instrument(toneOf("a")).param("k", { value: 1, max: 1 }).check()), []);
  const bad = /** @type {any} */ (tone()("a")).voice("a", { ratio: -1 });
  const ds = codes(h("mix").instrument(bad).param("k", { value: 2, max: 1 }).check());
  assert.equal(ds.filter((c) => c === "B004").length, 2, "the held Program's, and the declaration's own, though no check ran");
});

// suspected in the review

test("a check of a Program that holds Programs may not be async: what it said after an await would be lost", () => {
  const checks = { check: async (/** @type {any} */ _r, /** @type {any} */ ctx) => { await 0; void ctx.programs.lead.in.nope; } };
  assert.deepEqual(codes(mixOf("mix", checks).instrument(toneOf("lead")).check()), ["D038"]);
  assert.deepEqual(codes(mixOf("mix", { check: () => {} }).instrument(toneOf("lead")).check()), []);
});

test("defineUI tells its own builder's views, not those of another builder over the same definition", () => {
  const { dialect, grammar } = tone();
  const a = /** @type {any} */ (defineGrammar(dialect, grammar)), b = /** @type {any} */ (defineGrammar(dialect, grammar));
  defineUI(a, { views: { keys: { element: "tone-keys", module: "./tone-keys.js" } } });
  assert.equal(a("x").view.keys.known, true);
  assert.equal(b("y").view.keys.known, false);
});
