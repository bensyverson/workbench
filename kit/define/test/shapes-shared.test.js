// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// Shared values in a match (project/2026-11-29-shared-values-in-a-match-draft.md): a value is the tree it spells,
// measured once per argument before it is matched (spelled.js), within 100,000 values; the matcher is then handed
// finite trees only. Languages: a document outline, a circuit netlist, an org chart, none of them the kit's own.
// The comparison with a matcher that reuses nothing is prerelease/shapes-verify-3.prerelease.js.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, DefinitionError, name, data, rest, oneOf, listOf, recordOf, enumOf, run } from "../index.js";
import { matchShape, envOf, found, NESTING_CEILING } from "../shapes.js";
import { spelled, VALUE_CEILING } from "../spelled.js";
import { sideOf } from "../handles.js";

const plain = () => defineDialect({ name: "plain" });
const codes = (ds) => ds.map((d) => d.code);
/** A Grammar of one once slot `.body(<arg>)`. */
const oneSlot = (shapes, arg, check) => defineGrammar(plain(), { root: "doc", shapes, constructs: { doc: { opens: [name()], ...(check ? { check } : {}), slots: { body: { kind: "decl", args: [arg], once: true } } } } });
const match = (shapes, top, v) => { const o = found(); const value = matchShape(top, v, [0], o, undefined, envOf(shapes)); return { ...o, value }; };
const quick = (what, f, ms = 1000) => { const t = performance.now(); const r = f(); const took = performance.now() - t; assert.ok(took < ms, `${what} took ${took.toFixed(0)} ms`); return r; };

const ORG = { team: { "lead?": "string", "size?": data("number", { max: 9 }), "teams?": listOf("team") } };
/** An org chart in which every team holds the same team twice, `n` levels: n + 1 objects, 2^(n+1) - 1 places. */
const twinTeams = (n) => { let v = { lead: "x" }; for (let i = 0; i < n; i++) v = { teams: [v, v] }; return v; };

// ---- the measure ----

/** The tree a value spells, counted by writing it out: what spelled() must answer without writing it. */
const brute = (v) => (Array.isArray(v) ? v.reduce((n, x) => n + brute(x), 1) : v !== null && typeof v === "object" ? Object.values(v).reduce((n, x) => n + brute(x), 1) : 1);

test("the measure equals a brute count of the written-out tree, shared and not", () => {
  let s = 7;
  const r = () => { s = (Math.imul(s, 1664525) + 1013904223) >>> 0; return s / 2 ** 32; };
  let shared = 0;
  for (let i = 0; i < 600; i++) {
    const made = [];
    const gen = (d) => {
      if (made.length && r() < 0.3) { shared++; return made[Math.floor(r() * made.length)]; }
      if (d > 4 || r() < 0.3) return r() < 0.5 ? "s" : 1;
      const parts = Array.from({ length: Math.floor(r() * 4) }, () => gen(d + 1));
      const v = r() < 0.5 ? parts : Object.fromEntries(parts.map((x, k) => [`k${k}`, x]));
      made.push(v);
      return v;
    };
    const v = gen(0);
    assert.deepEqual(spelled(v, [0], 1e9), { count: brute(v) }, `case ${i}`);
  }
  assert.ok(shared > 200, `${shared} shared places generated`);
});

test("the measure stops past its ceiling and counts a value exactly at it", () => {
  assert.deepEqual(spelled([1, 2, 3], [0], 4), { count: 4 });
  assert.ok(spelled([1, 2, 3], [0], 3).count > 3);
  assert.ok(quick("60 shared levels", () => spelled(twinTeams(60), [0], VALUE_CEILING)).count > VALUE_CEILING);
  assert.ok(quick("a sparse list", () => spelled(new Array(4e9), [0], VALUE_CEILING)).count > VALUE_CEILING);
});

test("the measure names where a value comes round and what it is, and one object used twice is not a cycle", () => {
  const a = { body: [] };
  const b = { body: [a] };
  a.body.push("x", b);
  assert.deepEqual(spelled({ top: a }, [2], 100), { held: [2, "top", "body", 1, "body", 0], of: [2, "top"] });
  assert.deepEqual(spelled([b.body, b.body], [0], 100).held, [0, 0, 0, "body", 1, "body"]);
  const leaf = { n: 1 };
  assert.deepEqual(spelled([leaf, leaf, [leaf]], [0], 100), { count: 8 });
});

test("the measure takes a value deeper than the stack, and a getter that never stops making values", () => {
  let deep = [];
  for (let i = 0; i < 60000; i++) deep = [deep];
  assert.deepEqual(spelled(deep, [0], VALUE_CEILING), { count: 60001 });
  const endless = () => ({ get next() { return endless(); } });
  const plainGetter = { enumerable: true, get: () => Object.defineProperty({}, "next", plainGetter) };
  for (const v of [Object.defineProperty({}, "next", plainGetter)]) assert.ok(quick("an endless getter", () => spelled(v, [0], VALUE_CEILING)).count > VALUE_CEILING);
  assert.deepEqual(spelled(endless(), [0], 10).count > 10, true);
});

test("a handle weighs what its record form spells, so a record re-read never spells more than its call did", () => {
  const seams = { out: { note: { seamText: "f64" } }, in: {}, frames: {}, families: { out: {}, in: {} } };
  const h = sideOf({}, "out", seams, "lead", "synth").note;
  const recorded = { part: "lead", side: "out", name: "note" };
  assert.deepEqual(spelled(h, [0], 100), spelled(recorded, [0], 100));
  assert.deepEqual(spelled([h, h], [0], 100), { count: 9 });
});

// ---- the value budget ----

test("an argument holds 100,000 values: one more is one B004 and nothing of it is matched", () => {
  assert.equal(VALUE_CEILING, 100000);
  const g = oneSlot({}, data(listOf("number")));
  assert.deepEqual(codes(g("d").body(new Array(99999).fill(1)).check()), []);
  const over = new Array(100000).fill(1);
  over[0] = "not a number";
  const ds = g("d").body(over).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /argument 1: this value spells more than 100000 values, and an argument holds at most 100000 \(an object used in several places counts once per place\)$/);
  assert.match(ds[0].tip, /pass less in one argument/);
  // the budget is per argument, rest() arguments among them
  const many = defineGrammar(plain(), { root: "doc", constructs: { doc: { opens: [name()], slots: { body: { kind: "decl", args: [rest(data(listOf("number")))] } } } } });
  const half = () => new Array(60000).fill(1);
  assert.deepEqual(codes(many("d").body(half(), half()).check()), []);
});

test("an org chart that shares one team twice a level is refused by what it spells, at once, and a small one builds", () => {
  const g = oneSlot(ORG, data("team"));
  for (const n of [20, 60]) {
    const ds = quick(`${n} levels, check`, () => g("d").body(twinTeams(n)).check());
    assert.deepEqual(codes(ds), ["B004"]);
    assert.match(ds[0].message, /spells more than 100000 values/);
    quick(`${n} levels, build`, () => assert.throws(() => g("d").body(twinTeams(n)).build(), /B004/));
    quick(`${n} levels, run`, () => assert.deepEqual(codes(run(() => g("d").body(twinTeams(n))).diagnostics), ["B004"]));
  }
  assert.deepEqual(codes(g("d").body(twinTeams(8)).check()), []);
  // a misfit in a shared team is still said once per place
  const bad = { size: 40 };
  assert.deepEqual(codes(g("d").body({ teams: [bad, { teams: [bad] }] }).check()), ["B004", "B004"]);
  assert.deepEqual(g("d").body(twinTeams(3)).build().body, twinTeams(3));
});

// ---- a value that holds itself ----

const ring = (k) => Object.fromEntries(Array.from({ length: k }, (_, i) => [`stage${i}`, { "a?": `stage${(i + 1) % k}`, "b?": `stage${(i + 1) % k}`, "n?": "number" }]));

test("a value that holds itself is one B004 where it comes round, under rings of 1, 16 and 64 shapes", () => {
  for (const k of [1, 16, 64]) {
    const v = { n: "also wrong" };
    v.a = v;
    v.b = v;
    const g = oneSlot(ring(k), data("stage0"));
    const ds = quick(`ring of ${k}`, () => g("d").body(v).check());
    assert.deepEqual(codes(ds), ["B004"], `ring of ${k}`);
    assert.match(ds[0].message, /argument 1, key 'a': this value is the one at argument 1: it holds itself, so it has no end$/);
    assert.match(ds[0].tip, /a value may not hold itself/);
    quick(`ring of ${k}, build`, () => assert.throws(() => g("d").body(v).build(), /B004/));
    quick(`ring of ${k}, run`, () => assert.deepEqual(codes(run(() => g("d").body(v)).diagnostics), ["B004"]));
    const w = { n: 1, a: { n: 2 } };
    w.b = w.a;
    assert.deepEqual(codes(g("d").body(w).check()), [], "one object used twice holds nothing of itself");
  }
});

test("a back-pointer under a key the shape does not take is said as holding itself", () => {
  const top = { teams: [{ lead: "a" }] };
  top.teams[0].parent = top;
  const ds = oneSlot(ORG, data("team"))("d").body(top).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /key 'teams', item 1, key 'parent': this value is the one at argument 1: it holds itself/);
});

// ---- a getter the measure does not read: a class instance's, or one that is not enumerable ----

test("a class instance that is itself through getters is refused, and getters that make plain values still build", () => {
  const g = oneSlot(ring(1), data("stage0"));
  class Loop { get a() { return this; } get b() { return this; } }
  const ds = quick("two self-getters", () => g("d").body(new Loop()).check());
  assert.ok(ds.length >= 1 && ds.length <= 4 && ds.every((d) => d.code === "B004" && /holds itself/.test(d.message)), JSON.stringify(ds.map((d) => d.message)));
  const hidden = { a: {} };
  Object.defineProperty(hidden.a, "a", { value: hidden });
  Object.defineProperty(hidden.a, "b", { value: hidden });
  const dh = quick("a non-enumerable way back", () => g("d").body(hidden).check());
  assert.ok(dh.length >= 1 && dh.every((d) => d.code === "B004" && /holds itself/.test(d.message)), JSON.stringify(dh.map((d) => d.message)));
  class Chain { #k; constructor(k) { this.#k = k; } get a() { return this.#k ? new Chain(this.#k - 1) : undefined; } get n() { return this.#k; } }
  assert.deepEqual(codes(g("d").body(new Chain(3)).check()), []);
  assert.deepEqual(g("d").body(new Chain(2)).build().body, { a: { a: { n: 0 }, n: 1 }, n: 2 });
});

test("what a getter or an inherited key gives is measured too: one that holds itself or spells too much is one B004", () => {
  const forked = { "a?": "stage", "b?": "stage", "n?": "number" };
  const g = oneSlot({ stage: forked, team: ORG.team }, data("stage"));
  const behind = [
    ["a class's getter", (x) => new (class { get a() { return x; } })()],
    ["an inherited key", (x) => Object.create({ a: x })],
    ["a key that is not enumerable", (x) => Object.defineProperty({}, "a", { value: x })],
  ];
  // one way round first: with two, a matcher that does not see the cycle takes 2^64 ways round it
  for (const forks of [["a"], ["a", "b"]]) {
    const loop = {};
    for (const k of forks) loop[k] = loop;
    for (const [what, wrap] of behind) {
      const ds = quick(what, () => g("d").body(wrap(loop)).check());
      assert.deepEqual(codes(ds), ["B004"], `${what}, ${forks.length} ways round`);
      assert.match(ds[0].message, /argument 1, key 'a', key 'a': this value is the one at argument 1, key 'a': it holds itself/);
    }
  }
  // a stored team behind a getter spells what it spells, not what its holder shows
  class Club { get teams() { return [twinTeams(60)]; } }
  const ds = quick("60 shared levels behind a getter", () => oneSlot(ORG, data("team"))("d").body(new Club()).check());
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /argument 1, key 'teams': this value spells more than 100000 values/);
});

// ---- filed by review-shapes, older than the measure ----

test("a short value under many depth-bounded kinds of box is matched at once", { skip: "to file (review-shapes, 5257f4e; the same before it): a remembered refusal stands only under the counts it spelled out, so kinds that each nest twice, any inside any, are matched once per vector of counts (8 kinds, 18 objects: 3.6 s; 10 kinds, 22 objects: over 30 s)" }, () => {
  const names = Array.from({ length: 8 }, (_, i) => `box${i}`);
  const any = oneOf(...names);
  const shapes = Object.fromEntries(names.map((n) => [n, data({ "in?": any }, { depth: 2 })]));
  let v = {};
  for (let i = 0; i < 17; i++) v = { in: v };
  quick("18 objects", () => match(shapes, any, v), 1000);
});

// ---- shapes that are each other ----

const NET = { net: oneOf("net", "wire", recordOf("part"), "string"), wire: "net", part: { "a?": "wire", "b?": "part", "n?": "number" } };

test("names that are each other with nothing in between throw a TypeError naming D036", () => {
  const pins = { a: 1, b: 1 };
  for (const [top, v] of [["part", { a: pins, b: pins }], ["wire", 1], ["wire", { a: 1 }], ["net", "x"]]) {
    quick(`${top}`, () => assert.throws(() => match(NET, top, v), (e) => e instanceof TypeError && /D036/.test(e.message)));
  }
  assert.throws(() => match({ n: data("n") }, "n", 1), TypeError);
  assert.throws(() => oneSlot(NET, data("part")), (e) => e instanceof DefinitionError && e.diagnostics.some((d) => d.code === "D036"));
  // names that hold each other with a key or a list between them are matched, not thrown
  const apart = { a: oneOf("b", "string"), b: { "to?": "a", "all?": listOf("a") } };
  assert.deepEqual(match(apart, "a", { to: { all: ["x", {}] } }).errors, []);
});

// ---- the nesting ceiling is asked of every shape ----

/** `n` lists nested inline around a number, and a value that goes all the way down. */
const inline = (n) => { let shape = "number", value = 1; for (let i = 0; i < n; i++) { shape = listOf(shape); value = [value]; } return { shape, value }; };

test("lists nested inline are refused past 512 shapes down, never a RangeError, and 512 deep still match", () => {
  assert.equal(NESTING_CEILING, 512);
  const fits = inline(511);
  assert.deepEqual(match({}, fits.shape, fits.value).errors, []);
  for (const n of [512, 2000, 20000]) {
    const over = inline(n);
    const { errors } = match({}, over.shape, over.value);
    assert.equal(errors.length, 1, `${n} lists`);
    assert.match(errors[0].message, /this value is 513 shapes down from its argument, and a value nests at most 512 \(the kit's limit for all shapes together/);
    assert.match(errors[0].tip, /flatten it, or declare a part with a slot and name it/);
  }
  const under = inline(510);
  assert.deepEqual(codes(oneSlot({}, data(under.shape))("d").body(under.value).check()), [], "data() and 510 lists are 511, and the number is 512");
  const past = inline(511);
  assert.deepEqual(codes(oneSlot({}, data(past.shape))("d").body(past.value).check()), ["B004"]);
});

test("a value refused as too far down is read only a few shapes further, however much its shape nests inline", () => {
  const around = (n, shape, value) => { for (let i = 0; i < n; i++) { shape = listOf(shape); value = [value]; } return { shape, value }; };
  // the inner name stands at 513 shapes down; its own shape nests 100 more, with a misfit at the bottom
  const inner = around(100, "number", "x");
  const outer = around(511, "inner", inner.value);
  const { errors } = match({ outer: outer.shape, inner: inner.shape }, "outer", outer.value);
  assert.equal(errors.length, 1);
  assert.match(errors[0].message, /this inner is 513 shapes down from its argument/);
  // and a misfit at its own level is still what is said
  assert.match(match({ outer: outer.shape, inner: inner.shape }, "outer", around(511, "inner", 5).value).errors[0].message, /expected a list, got 5/);
});

test("defineGrammar refuses shapes nested inline past 512 with D011, in a spec, an opening and a shapes entry", () => {
  const refused = (def) => { try { defineGrammar(plain(), def); } catch (e) { assert.ok(e instanceof DefinitionError, `${e?.name}: ${e?.message?.slice(0, 80)}`); return codes(e.diagnostics); } return []; };
  const slot = (shape, shapes) => ({ root: "doc", ...(shapes ? { shapes } : {}), constructs: { doc: { opens: [name()], slots: { body: { kind: "decl", args: [data(shape)] } } } } });
  // data() is one of the 512
  assert.deepEqual(refused(slot(inline(511).shape)), []);
  assert.deepEqual(refused(slot(inline(512).shape)), ["D011"]);
  for (const n of [2000, 5000, 50000]) assert.deepEqual(refused(slot(inline(n).shape)), ["D011"], `${n} lists`);
  let objects = "number";
  for (let i = 0; i < 5000; i++) objects = { k: oneOf(recordOf(objects), "string") };
  assert.deepEqual(refused(slot(objects)), ["D011"]);
  assert.deepEqual(refused(slot("deep", { deep: inline(5000).shape })), ["D011"]);
  assert.deepEqual(refused(slot("deep", { deep: inline(512).shape })), []);
  assert.deepEqual(refused({ root: "doc", constructs: { doc: { opens: [name(), data(inline(5000).shape)], slots: {} } } }), ["D011"]);
  assert.throws(() => defineGrammar(plain(), slot(inline(2000).shape)), /nests more than 512 shapes inline/);
  // the count ends on shape objects shared at every level, and leaves one that holds itself to D036
  let shared = "number";
  for (let i = 0; i < 12; i++) shared = { a: shared, b: shared };
  assert.deepEqual(refused(slot(shared)), []);
  const held = { size: "number" };
  held.items = listOf(held);
  assert.deepEqual(refused(slot(held)), ["D036"]);
});

// ---- what a remembered match asked is handed up ----

test("a match remembered under one branch carries what a name two down asked: refused where that is too deep, taken where it is not", () => {
  // the box holds a mid, which holds a lead: how deep that lead is depends on the branch the box was reached under
  const shapes = { lead: data({ kind: enumOf(["lead"]), "box?": "box" }, { depth: 1 }), team: { kind: enumOf(["team"]), "box?": "box" }, box: { "inner?": "mid" }, mid: { "who?": "lead" } };
  const holding = (k) => ({ kind: k, box: { inner: { who: { kind: "lead" } } } });
  assert.equal(match(shapes, oneOf("team", "lead"), holding("lead")).errors.length, 1, "a lead inside a lead is 2 deep");
  assert.deepEqual(match(shapes, oneOf("lead", "team"), holding("team")).errors, [], "a lead inside a team is 1 deep");
});
