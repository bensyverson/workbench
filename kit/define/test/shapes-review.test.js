// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// Review probes for named shapes (528e764) and the provisional tree helpers (436eaca). The language is an org chart:
// a company of people, each seat held by one person, teams of teams. A skipped probe is a filed finding's red test.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, DefinitionError, exact, name, ref, data, opt, rest, lambda, oneOf, listOf, recordOf, enumOf, run, siteOf } from "../index.js";
import { NESTING_CEILING } from "../shapes.js";

const plain = () => defineDialect({ name: "plain" });
const lineHere = () => Number([...(new Error().stack ?? "").matchAll(/shapes-review\.test\.js:(\d+)/g)][1]?.[1]);
/** @param {any[]} ds */
const codes = (ds) => ds.map((d) => d.code);
/** A Grammar of one once slot `.body(<value of "node">)`. @param {Record<string, unknown>} shapes @param {unknown} [arg] @param {Function} [check] */
const withShapes = (shapes, arg = data("node"), check) => ({ root: "doc", shapes, constructs: { doc: { opens: [name()], ...(check ? { check } : {}), slots: { body: { kind: "decl", args: [arg], once: true } } } } });

// ---- an org chart ----

/** @param {{ check?: Function, deptCheck?: Function, record?: string, use?: string }} [o] */
const org = (o = {}) => defineGrammar(plain(), { root: "company",
  shapes: {
    unit: oneOf("team", "seat"),
    team: { title: "string", "budget?": data("number", { min: 0, max: 100 }), reports: listOf("unit") },
    seat: { title: "string", "holder?": ref("person", { use: o.use ?? "once" }), "level?": data("number", { above: 0, below: 10, whole: true }) },
  },
  constructs: {
    company: { opens: [name()], ...(o.check ? { check: o.check } : {}), slots: {
      person: { kind: "decl", args: [name("person")] },
      chart: { kind: "decl", args: [data("unit")] },
      board: { kind: "decl", args: [name("board"), data(listOf("seat")), rest(data("unit"))] },
      map: { kind: "decl", args: [data(recordOf("unit"))], once: true },
      ceo: { kind: "decl", args: [ref("person", { use: o.use ?? "once" })], once: true },
      mention: { kind: "decl", args: [rest(ref("person"))] },
    } },
    dept: { parent: "company", opens: [name(), opt(ref("person", { use: o.use ?? "once" }))], ...(o.record ? { record: o.record } : {}), ...(o.deptCheck ? { check: o.deptCheck } : {}), slots: {
      tree: { kind: "decl", args: [data("unit")], once: true },
      extra: { kind: "decl", args: [opt(data("unit")), opt(data(recordOf(ref("person", { use: o.use ?? "once" }))))] },
    } },
  } });

const TREE = () => ({ title: "eng", budget: 5, reports: [{ title: "lead", holder: "ann", level: 3 }, { title: "infra", reports: [{ title: "sre", holder: "bob" }, { title: "open" }] }] });

// ---- found sound (green on first run) ----

test("sound: every node's shape, value, parent and address agree with the record and siteOf, in both record forms", () => {
  for (const record of [undefined, "calls"]) {
    const seen = [];
    const collect = (/** @type {string[]} */ ...slots) => (/** @type {any} */ _r, /** @type {any} */ ctx) => { for (const s of slots) seen.push(...ctx.nodes(s)); };
    const p = org({ check: collect("chart", "board", "map"), deptCheck: collect("tree", "extra"), record, use: "atMostOnce" })("acme").person("ann").person("bob").person("cy");
    p.chart(TREE()).chart({ title: "solo" });
    p.board("main", [{ title: "chair", holder: "cy" }, { title: "vice" }], { title: "adv", reports: [{ title: "x" }] }, { title: "y" });
    p.map({ a: { title: "ma" }, b: { title: "mb", reports: [{ title: "mc" }] } });
    const ops = p.dept("ops");
    ops.tree({ title: "ops", reports: [{ title: "o1" }] });
    ops.extra(undefined, {});
    ops.extra({ title: "e2" });
    const built = p.build();
    seen.length = 0;
    assert.deepEqual(codes(p.check()), []);
    assert.equal(seen.length, 17);
    for (const n of seen) {
      const site = siteOf(built, n.at.address);
      assert.ok(site, n.at.address);
      assert.equal(site.value, n.value, n.at.address);
      assert.deepEqual([site.slot, site.arg, site.path], [n.at.slot, n.at.arg, n.at.path]);
      assert.equal(n.shape, "reports" in n.value ? "team" : "seat", n.at.address);
      if (n.parent) assert.ok(seen.includes(n.parent) && n.parent.value.reports.includes(n.value) && n.depth === n.parent.depth + 1, n.at.address);
      else assert.equal(n.depth, 1);
    }
    assert.equal(seen.find((n) => n.value.title === "o1").at.address, record === "calls" ? "arg.ops.tree#0:0.reports[0]" : "arg.ops.tree:0.reports[0]");
  }
});

test("sound: each person once across a tree, an opening, a rest tail and a recordOf is legal; a ref without use is free", () => {
  const p = org()("acme").person("ann").person("bob").person("cy").person("di").person("ed").person("flo");
  p.chart({ title: "t", reports: [{ title: "s", holder: "ann" }] }).ceo("bob").mention("ann", "ann", "bob");
  p.board("main", [{ title: "c", holder: "cy" }], { title: "s2", holder: "di" });
  p.dept("ops", "ed").extra(undefined, { k: "flo" });
  assert.deepEqual(codes(p.check()), []);
  const twice = org()("acme").person("ann").person("bob");
  twice.board("main", [], { title: "s2", holder: "ann" }, { title: "s3", holder: "ann" });
  twice.dept("ops", "bob");
  twice.dept("it", "bob");
  assert.deepEqual(codes(twice.check()), ["B018", "B018"]);
  assert.deepEqual(codes(org()("acme").person("ann").person("ann").ceo("zed").check()), ["B002", "B003", "B019"]);
});

test("sound: an override through a node's address is matched as the text would be", async () => {
  globalThis.__reviewOrg = org();
  const text = `export default ($) => globalThis.__reviewOrg("acme").person("ann").person("bob").chart(${JSON.stringify(TREE())});`;
  const fn = (await import(`data:text/javascript;base64,${Buffer.from(text).toString("base64")}`)).default;
  const at = "acme.chart#0:0.reports[1].reports[1]";
  assert.deepEqual(run(fn, { args: { [at]: { title: "t", reports: [] } } }).record.chart[0].reports[1].reports[1], { title: "t", reports: [] });
  assert.deepEqual(codes(run(fn, { args: { [at]: { title: "t", holder: "ann" } } }).diagnostics), ["B018"]);
  assert.deepEqual(codes(run(fn, { args: { "acme.chart#0:0.reports[0].level": 10 } }).diagnostics).slice(0, 1), ["B004"]);
  delete globalThis.__reviewOrg;
});

// ---- fixed in review ----

test("a named shape with more values than one call takes arguments builds (was a RangeError from push(...))", () => {
  // an argument holds at most 100,000 values, which one call takes as arguments on an empty stack: 400 lists above the
  // wide one leave less of it, as push(...list) would find
  let shape = "node", wide = Array.from({ length: 99000 }, () => []);
  for (let i = 0; i < 400; i++) { shape = listOf(shape); wide = [wide]; }
  const g = defineGrammar(plain(), withShapes({ node: listOf("node") }, data(shape)));
  assert.deepEqual(codes(g("d").body(wide).check()), []);
});

test("ctx.nodes over a wide value takes time in its size, not its square", () => {
  let count = 0, took = 0;
  const g = defineGrammar(plain(), withShapes({ node: listOf("node") }, data("node"), (/** @type {any} */ _r, /** @type {any} */ ctx) => {
    const started = performance.now();
    const nodes = ctx.nodes("body");
    took = performance.now() - started;
    count = nodes.length;
    assert.equal(nodes[30000].parent, nodes[0]);
    assert.equal(nodes[30001].parent, nodes[30000], "a node after a sibling's subtree still finds its own parent");
    assert.equal(nodes[30002].parent, nodes[0]);
  }));
  const wide = Array.from({ length: 30000 }, () => []);
  wide[29999] = [[]];
  wide.push([]);
  assert.deepEqual(codes(g("d").body(wide).check()), []);
  assert.equal(count, 30003);
  assert.ok(took < 500, `ctx.nodes took ${took.toFixed(0)} ms for ${count} nodes`);
});

test("inside a named shape, a oneOf's nearest form is said by what refuses it, not by a number that is merely not finite", () => {
  const g = defineGrammar(plain(), withShapes({ node: oneOf({ a: oneOf({ x: "number", y: "string" }, "string") }, { b: "number" }) }));
  const ds = g("d").body({ a: { x: Infinity, y: 2 } }).check();
  assert.ok(ds.length >= 1 && ds.every((d) => d.code === "B004"), JSON.stringify(ds));
  assert.ok(ds.some((d) => /key 'a', key 'y': expected a string, got 2/.test(d.message)), JSON.stringify(ds.map((d) => d.message)));
});

// ---- filed: red probes ----

test("a chain under a oneOf of named shapes that share a key is matched in time linear in its depth", () => {
  const g = defineGrammar(plain(), withShapes({
    node: oneOf("lead", "team", "role"),
    lead: { kind: enumOf(["lead"]), "reports?": listOf("node") },
    team: { kind: enumOf(["team"]), "reports?": listOf("node") },
    role: { kind: enumOf(["role"]), "reports?": listOf("node") },
  }));
  /** @type {any} */
  let tree = { kind: "role" };
  for (let i = 1; i < 12; i++) tree = { kind: ["lead", "team", "role"][i % 3], reports: [tree] };
  const started = performance.now();
  assert.deepEqual(codes(g("d").body(tree).check()), []);
  assert.ok(performance.now() - started < 500, `matching took ${(performance.now() - started).toFixed(0)} ms`);
});

test("a lambda deep under a oneOf that holds itself is matched in time linear in its depth", () => {
  const d = defineDialect({ name: "tiny", numberType: "f64", text: () => "", spaces: { s: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: { k: { params: [], returns: "f64", space: "s" } } });
  const g = defineGrammar(d, withShapes({ node: oneOf({ f: lambda("k") }, { kid: "node" }) }));
  /** @type {any} */
  let tree = { f: () => 1 };
  for (let i = 1; i < 18; i++) tree = { kid: tree };
  const started = performance.now();
  assert.deepEqual(codes(g("d").body(tree).check()), []);
  assert.ok(performance.now() - started < 500, `matching took ${(performance.now() - started).toFixed(0)} ms`);
});

test("a value within the ceiling of each of many named shapes is matched or refused, never a RangeError", () => {
  /** @type {Record<string, unknown>} */
  const shapes = { node: { "next?": "s1" } };
  for (let i = 1; i < 20; i++) shapes[`s${i}`] = { "next?": i === 19 ? "node" : `s${i + 1}` };
  const g = defineGrammar(plain(), withShapes(shapes));
  /** @type {any} */
  let tree = {};
  for (let i = 1; i < 20 * 64; i++) tree = { next: tree };
  assert.doesNotThrow(() => g("d").body(tree).check());
});

test("a chain 64 deep under a oneOf of named shapes builds at once, and the 65th level is the per-name ceiling's B004", () => {
  const g = defineGrammar(plain(), withShapes({
    node: oneOf("lead", "team", "role"),
    lead: { kind: enumOf(["lead"]), "reports?": listOf("node") },
    team: { kind: enumOf(["team"]), "reports?": listOf("node") },
    role: { kind: enumOf(["role"]), "reports?": listOf("node") },
  }));
  const chain = (/** @type {number} */ n) => { /** @type {any} */ let tree = { kind: "role" }; for (let i = 1; i < n; i++) tree = { kind: ["lead", "team", "role"][i % 3], reports: [tree] }; return tree; };
  const started = performance.now();
  assert.deepEqual(codes(g("d").body(chain(64)).check()), []);
  const ds = g("d").body(chain(65)).check();
  assert.ok(performance.now() - started < 500, `matching took ${(performance.now() - started).toFixed(0)} ms`);
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /this node is 65 deep, and a node nests at most 64 \(the kit's limit of 64\)/);
});

test("a match made under one branch does not stand under another that leaves a declared depth less room", () => {
  // each branch of node reaches the reports under another name, so the reports are asked for under two trails:
  // one in which a lead is already open, one in which none is
  const g = defineGrammar(plain(), withShapes({
    node: oneOf("lead", "team"),
    lead: data({ kind: enumOf(["lead"]), "reports?": listOf("node") }, { depth: 2 }),
    team: { kind: enumOf(["team"]), "reports?": listOf("node") },
  }));
  const under = (/** @type {string[]} */ ...kinds) => kinds.reduceRight((/** @type {any} */ inside, kind) => ({ kind, ...(inside ? { reports: [inside] } : {}) }), null);
  assert.deepEqual(codes(g("d").body(under("team", "lead", "lead")).check()), [], "two leads under a team are 2 deep");
  assert.deepEqual(codes(g("d").body(under("lead", "team", "lead")).check()), []);
  // a third lead is past depth: 2, under the lead branch and under no other, so the value fits no form
  assert.deepEqual(codes(g("d").body(under("lead", "lead", "lead")).check()), ["B004"]);
  assert.deepEqual(codes(g("d").body(under("team", "lead", "team", "lead", "team", "lead")).check()), ["B004"]);
  assert.deepEqual(codes(g("d").body(under("team", "lead", "team", "team", "lead", "team")).check()), []);
});

test("a value past the nesting ceiling is B004 at its place, as the per-name ceiling refuses, and one at the ceiling builds", () => {
  /** @type {Record<string, unknown>} */
  const shapes = { node: { "next?": "s1" } };
  for (let i = 1; i < 20; i++) shapes[`s${i}`] = { "next?": i === 19 ? "node" : `s${i + 1}` };
  const g = defineGrammar(plain(), withShapes(shapes));
  const chain = (/** @type {number} */ n) => { /** @type {any} */ let tree = {}; for (let i = 1; i < n; i++) tree = { next: tree }; return tree; };
  // a level is two shapes down here, the name and its object, after the data() of the spec
  assert.equal(NESTING_CEILING, 512);
  assert.deepEqual(codes(g("d").body(chain(255)).check()), []);
  const ds = g("d").body(chain(256)).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /this value is 513 shapes down from its argument, and a value nests at most 512 \(the kit's limit for all shapes together/);
  assert.match(ds[0].tip, /flatten it, or declare a part with a slot and name it/);
  assert.deepEqual(codes(g("d").body(chain(20 * 64)).check()), ["B004"], "said once, however far past it the value goes");
  // under one more shape it is a name that stands at 513: it is named, and too deep is said of it only when it is
  // otherwise its shape
  const listed = defineGrammar(plain(), withShapes(shapes, data(listOf("node"))));
  assert.match(listed("d").body([chain(256)]).check()[0].message, /this s\d+ is 513 shapes down from its argument/);
  const odd = chain(255);
  let last = odd;
  while (last.next) last = last.next;
  last.next = { nest: 1 };
  assert.match(listed("d").body([odd]).check()[0].message, /has the key 'nest', which this shape does not take/);
});

test("one object held in two places at every level is refused or matched in bounded time", () => {
  const g = defineGrammar(plain(), withShapes({ node: { "inside?": listOf("node") } }));
  /** @type {any} */
  let dag = {};
  for (let i = 1; i < 22; i++) dag = { inside: [dag, dag] };
  const started = performance.now();
  g("d").body(dag).check();
  assert.ok(performance.now() - started < 1000, `matching took ${(performance.now() - started).toFixed(0)} ms`);
});

test("B018 is placed at the use the text makes second, and says the first is the earlier one", () => {
  const p = org()("acme").person("ann");
  const first = lineHere() + 1;
  p.dept("ops", "ann");
  p.ceo("ann");
  const ds = p.check();
  assert.deepEqual(codes(ds), ["B018"]);
  assert.equal(ds[0].loc.start.line, first + 1);
});

test("a call refused for its shape does not also report its names as never used", () => {
  const ds = org()("acme").person("ann").chart({ title: 5, reports: [{ title: "s", holder: "ann" }] }).check();
  assert.deepEqual(codes(ds), ["B004"]);
});

test("an opt() or rest() that holds itself is D036, not a RangeError", () => {
  const d036 = (/** @type {unknown} */ spec) => (/** @type {any} */ e) => e instanceof DefinitionError && e.diagnostics.some((/** @type {any} */ d) => d.code === "D036" && /holds itself/.test(d.message)) && !e.diagnostics.some((/** @type {any} */ d) => d.code !== "D036") && spec !== null;
  const o = opt(data("number"));
  o.of = o;
  assert.throws(() => defineGrammar(plain(), withShapes({}, o)), d036(o));
  const r = rest(data("number"));
  r.spec = r;
  assert.throws(() => defineGrammar(plain(), withShapes({}, r)), d036(r));
  // through another: each holds the other
  const [a, b] = [opt(data("number")), opt(data("number"))];
  a.of = b;
  b.of = a;
  assert.throws(() => defineGrammar(plain(), withShapes({}, a)), d036(a));
  // in an opening, where the record key is read through opt()
  assert.throws(() => defineGrammar(plain(), { root: "doc", constructs: { doc: { opens: [name(), o], slots: {} } } }), d036(o));
  // what still stands: an opt() or rest() of a spec builds, and one inside another is D011 as before
  const g = defineGrammar(plain(), { root: "doc", constructs: { doc: { opens: [name(), opt(ref("seat", { as: "lead" }))], slots: { seat: { kind: "decl", args: [name("seat"), rest(data("number"))] } } } } });
  assert.deepEqual(codes(g("d", "s").seat("s", 1, 2).check()), []);
  assert.throws(() => defineGrammar(plain(), withShapes({}, opt(opt(data("number"))))), (/** @type {any} */ e) => e instanceof DefinitionError && e.diagnostics.every((/** @type {any} */ d) => d.code === "D011"));
});

test("D036 names the shape that cannot end, not every shape that needs it", () => {
  /** @param {Record<string, unknown>} shapes */
  const named = (shapes) => { try { defineGrammar(plain(), withShapes(shapes)); return []; } catch (e) { return /** @type {any} */ (e).diagnostics.filter((/** @type {any} */ d) => d.code === "D036").map((/** @type {any} */ d) => d.path[1]); } };
  // node holds itself, and could end, but for a b that cannot
  assert.deepEqual(named({ node: { "x?": "node", y: "b" }, b: { z: "b" } }), ["b"]);
  // a loop of two is both of them; a third shape that holds the loop, and itself, is not it
  assert.deepEqual(named({ node: { "more?": "node", first: "odd" }, odd: { next: "even" }, even: { next: "odd" } }), ["odd", "even"]);
  // a shape on the loop is named even when it also needs a loop of its own that cannot end
  assert.deepEqual(named({ node: { next: "node", y: "b" }, b: { z: "b" } }), ["node", "b"]);
  // nothing is refused once the loop can end
  assert.deepEqual(named({ node: { "x?": "node", y: "b" }, b: { "z?": "b" } }), []);
});
