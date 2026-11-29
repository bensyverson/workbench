// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// Review probes for cd5ba90: the matcher's memo and nesting ceiling, D036's loops, and the revised tree helpers. Three
// languages, none of them the kit's own: a document outline, a circuit netlist, an expression tree. A skipped probe
// is a filed finding's red test.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, DefinitionError, name, ref, data, opt, rest, lambda, oneOf, listOf, recordOf } from "../index.js";
import { matchShape, envOf, found, refusals, NESTING_CEILING } from "../shapes.js";
import { cannotStop } from "../validate-shapes.js";

const plain = () => defineDialect({ name: "plain" });
/** @param {any[]} ds */
const codes = (ds) => ds.map((d) => d.code);
/** A Grammar of one once slot `.body(<arg>)`. @param {Record<string, unknown>} shapes @param {unknown} arg */
const oneSlot = (shapes, arg) => defineGrammar(plain(), { root: "doc", shapes, constructs: { doc: { opens: [name()], slots: { body: { kind: "decl", args: [arg], once: true } } } } });
/** What defineGrammar refuses a Grammar's shapes for, as `<code> <shape>`. @param {Record<string, unknown>} shapes */
const refusedFor = (shapes) => {
  try { oneSlot(shapes, data(Object.keys(shapes)[0])); return []; } catch (e) { assert.ok(e instanceof DefinitionError, String(e)); return e.diagnostics.map((d) => `${d.code} ${d.path.at(-1)}`); }
};

// ---- a document outline: three kinds of block, each holding blocks under the same key ----

const OUTLINE = {
  block: oneOf("section", "aside", "figure"),
  section: { "title?": "string", "body?": listOf("block") },
  aside: { "note?": "string", "body?": listOf("block") },
  figure: { "src?": "string", "body?": listOf("block") },
};
/** @param {number} n @param {unknown} leaf */
const nested = (n, leaf) => { let v = leaf; for (let i = 0; i < n; i++) v = { body: [v] }; return v; };

test("one object used twice does not make the matcher slower than it was with no memo at all", () => {
  // Every level's three branches reach the level below under another trail. Once an object has been met in two
  // places a match stands only under the very same trail, so every lookup misses; before the fix each miss also
  // read every match kept for that name and place, one per trail: 3^depth entries, 9^depth comparisons (7 deep:
  // 3.7 s, 8 deep: 135 s; the matcher before cd5ba90 and one with no memo: 0.08 s and 0.23 s).
  const leaf = {};
  const g = oneSlot(OUTLINE, data("block"));
  const started = performance.now();
  assert.deepEqual(codes(g("d").body(nested(7, { body: [leaf, leaf] })).check()), []);
  assert.ok(performance.now() - started < 1000, `matching took ${(performance.now() - started).toFixed(0)} ms`);
});

test("one object used twice somewhere in a value leaves the rest of it matched once per place", { skip: "to file (rev-shapes, cd5ba90): met.twice is one flag for the whole argument, so a single reused object anywhere turns the memo off everywhere and a oneOf of names that share a key is 3^depth again (11 deep: seconds; 14 deep: out of memory, as before I9Hcc8)" }, () => {
  const leaf = {};
  const g = oneSlot(OUTLINE, data("block"));
  const started = performance.now();
  assert.deepEqual(codes(g("d").body(nested(11, { body: [leaf, leaf] })).check()), []);
  assert.ok(performance.now() - started < 500, `matching took ${(performance.now() - started).toFixed(0)} ms`);
});

test("sound: an outline with a reused block builds the record a fresh copy of it builds", () => {
  const g = oneSlot(OUTLINE, data("block"));
  const note = { note: "see above", body: [{ src: "a.png" }] };
  const shared = g("d").body({ title: "t", body: [note, { body: [note, { title: "u" }] }, note] }).build();
  const copy = () => structuredClone(note);
  const fresh = g("d").body({ title: "t", body: [copy(), { body: [copy(), { title: "u" }] }, copy()] }).build();
  assert.deepEqual(shared, fresh);
});

test("a misfit deep in an outline whose forms share their keys is said at its own place", { skip: "to file (rev-shapes; older than cd5ba90, in 528e764's oneOf): when every form of a oneOf of names refuses a value for the same misfit inside it, the forms tie, and a tie lists the forms at the oneOf's own place; that repeats at every level, so the misfit is said at 'argument 1' and its place is lost. API.md: 'A misfit names its own place once, however deep'" }, () => {
  const g = oneSlot(OUTLINE, data("block"));
  const ds = g("d").body({ title: "a", body: [{ title: "b", body: [{ title: 5 }] }] }).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /argument 1, key 'body', item 1, key 'body', item 1/);
});

test("a shape nested inline past the matcher's stack is refused with a code, by defineGrammar or at the call", { skip: "to file (rev-shapes, cd5ba90): NESTING_CEILING is asked only where a named value is met, so 2,000 lists nested inline with no name on the way pass defineGrammar and overflow the stack in .check() (a RangeError; 5,000 overflow defineGrammar itself). shapes.js says the count 'is what bounds its stack'" }, () => {
  let shape = "number";
  let value = 1;
  for (let i = 0; i < 2000; i++) { shape = listOf(shape); value = [value]; }
  let ds;
  try { ds = oneSlot({}, data(shape))("d").body(value).check(); } catch (e) { assert.ok(e instanceof DefinitionError, `${e?.name}`); return; }
  assert.deepEqual(codes(ds), ["B004"]);
});

// ---- a circuit netlist: stages that hold each other in a ring, and nets each driven once ----

/** A ring of `k` shapes, each holding the next under `to` and any number of the next under `taps`. @param {number} k */
const ringOf = (k) => Object.fromEntries(Array.from({ length: k }, (_, i) => [`stage${i}`, { "to?": `stage${(i + 1) % k}`, "taps?": listOf(`stage${(i + 1) % k}`) }]));
/** @param {number} n */
const wired = (n) => { /** @type {any} */ let v = {}; for (let i = 1; i < n; i++) v = { to: v }; return v; };

test("sound: the nesting ceiling counts one path down, whatever the ring's size, and not what siblings spent", () => {
  assert.equal(NESTING_CEILING, 512);
  for (const k of [5, 9, 23]) {
    const g = oneSlot(ringOf(k), data("stage0"));
    // a level here is two shapes: the name and its object
    assert.deepEqual(codes(g("d").body(wired(256)).check()), [], `ring of ${k}: 256 levels are 512 shapes`);
    const ds = g("d").body(wired(257)).check();
    assert.deepEqual(codes(ds), ["B004"], `ring of ${k}`);
    assert.match(ds[0].message, /is 514 shapes down from its argument, and a value nests at most 512/);
    assert.doesNotThrow(() => g("d").body(wired(30000)).check());
  }
  // forty siblings, each at the ceiling, under one list: three shapes before the first stage, so 255 levels each
  const g = oneSlot(ringOf(9), data(listOf("stage0")));
  assert.deepEqual(codes(g("d").body(Array.from({ length: 40 }, () => wired(255))).check()), []);
  // and siblings below the top: each tap is its own path
  const fan = wired(200);
  let at = fan;
  for (let i = 0; i < 150; i++) at = at.to;
  at.taps = Array.from({ length: 20 }, () => wired(256 - 152));
  const gf = oneSlot(ringOf(9), data("stage0"));
  assert.deepEqual(codes(gf.call(null, "d").body(fan).check()), []);
  at.taps.push(wired(256 - 150));
  assert.deepEqual(codes(gf.call(null, "d").body(fan).check()), ["B004"], "one tap past the ceiling is refused, alone");
});

test("a value that holds itself under a ring of shapes is refused where it first comes round, not once per way round", { skip: "to file (rev-shapes, cd5ba90; kin to eFQKDz a): a value is held only by a value of the same name, so under a ring of k shapes a value that holds itself twice is met k times before it is found: 2^k matches and 2^k diagnostics (16 shapes: 65,536 B004s, 0.3 s; 18: 262,144, 1.4 s). README says it is found at its second meeting" }, () => {
  const ring = Object.fromEntries(Array.from({ length: 16 }, (_, i) => [`stage${i}`, { "a?": `stage${(i + 1) % 16}`, "b?": `stage${(i + 1) % 16}` }]));
  const v = {};
  v.a = v;
  v.b = v;
  const started = performance.now();
  const ds = oneSlot(ring, data("stage0"))("d").body(v).check();
  assert.ok(ds.length >= 1 && ds.length <= 4, `${ds.length} diagnostics`);
  assert.ok(performance.now() - started < 100, `matching took ${(performance.now() - started).toFixed(0)} ms`);
});

const netlist = (/** @type {{ tip?: string, probeTip?: string }} */ o = {}) => defineGrammar(plain(), { root: "board",
  shapes: {
    part: oneOf("chip", "bus"),
    chip: { kind: "string", "out?": ref("net", { use: "once", ...(o.tip ? { tip: o.tip } : {}) }), "ins?": listOf(ref("net")), "gain?": data("number", { min: 1, max: 8, whole: true }) },
    bus: { label: "string", parts: listOf("part", { min: 1 }) },
  },
  constructs: {
    board: { opens: [name()], slots: {
      net: { kind: "decl", args: [name("net")] },
      place: { kind: "decl", args: [data("part")] },
      probe: { kind: "decl", args: [ref("net", { use: "atMostOnce", ...(o.probeTip ? { tip: o.probeTip } : {}) })], once: true },
      label: { kind: "decl", args: [data("string")] },
    } },
    module: { parent: "board", opens: [name(), opt(ref("net", { use: "once" }))], slots: {
      fit: { kind: "decl", args: [data("part")] },
      pin: { kind: "decl", args: [name("pin", { within: "module" })] },
      wire: { kind: "decl", args: [ref("pin", { use: "once" }), data("number")] },
    } },
  } });

test("sound: on a netlist, B018 is at the later call whatever instance made it, and takes the tip of the ref it was written through", () => {
  const g = netlist({ tip: "drive each net from exactly one chip's out", probeTip: "probe a net nothing else drives" });
  const b = g("b").net("a").net("c");
  b.module("m1", "a");
  b.place({ kind: "and", out: "a" });
  b.place({ kind: "or", out: "c" });
  const ds = b.check();
  assert.deepEqual(codes(ds), ["B018"]);
  assert.match(ds[0].message, /^board 'b', \.place: argument 1, key 'out': the net 'a' is used a second time; its first use is in the opening, argument 2/);
  assert.equal(ds[0].tip, "drive each net from exactly one chip's out");
  const p = g("b").net("a");
  p.place({ kind: "and", out: "a" });
  p.probe("a");
  const dp = p.check();
  assert.deepEqual(codes(dp), ["B018"]);
  assert.match(dp[0].message, /^board 'b', \.probe: /);
  assert.equal(dp[0].tip, "probe a net nothing else drives");
});

test("sound: on a netlist, a refused call hides B019 for the nets it could have named, in its own scope, and no others", () => {
  const g = netlist({ tip: "drive each net from exactly one chip's out" });
  const b = g("b").net("a").net("c").net("d");
  b.place({ label: "bus", parts: [{ kind: "and", out: "a" }, { kind: "or", out: "c", gain: 99 }] });
  const ds = b.check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.equal(ds[0].tip, "give a value of at most 8");
  // a refusal in a slot whose specs reach no use ref hides nothing, and the B019 takes the Grammar's tip
  const l = g("b").net("a").net("c");
  l.label(5);
  l.place({ kind: "and", out: "a" });
  const dl = l.check();
  assert.deepEqual(codes(dl), ["B004", "B019"]);
  assert.match(dl[1].message, /the net 'c' is never used/);
  assert.equal(dl[1].tip, "drive each net from exactly one chip's out");
  // per `within` instance: m1's refused wire hides m1's unused pin, not m2's
  const s = g("b");
  const m1 = s.module("m1");
  m1.pin("p").pin("q");
  m1.wire("p", "x");
  s.module("m2").pin("r");
  const dm = s.check();
  assert.deepEqual(codes(dm), ["B004", "B019"]);
  assert.match(dm[1].message, /the pin 'r' is never used in module 'm2'/);
});

test("sound: a tip is refused without use, when empty, and when not a string, also inside a named shape", () => {
  const withRef = (/** @type {unknown} */ r, shapes = {}) => () => defineGrammar(plain(), { root: "board", shapes, constructs: { board: { opens: [name()], slots: { net: { kind: "decl", args: [name("net")] }, probe: { kind: "decl", args: [r] } } } } });
  const d011 = (/** @type {() => unknown} */ f, /** @type {RegExp} */ said) => assert.throws(f, (e) => e instanceof DefinitionError && e.diagnostics.length === 1 && e.diagnostics[0].code === "D011" && said.test(e.diagnostics[0].message));
  d011(withRef(ref("net", { tip: "x" })), /goes beside use/);
  d011(withRef(ref("net", { use: "once", tip: "  " })), /tip is the fix line as a string/);
  d011(withRef(data("chip"), { chip: { "out?": ref("net", { use: "once", tip: 5 }) } }), /tip is the fix line as a string, not 5/);
  assert.doesNotThrow(withRef(ref("net", { use: "atMostOnce", tip: "x" })));
});

// ---- an expression tree ----

test("sound: D036 is said of the loops that cannot end and of no shape that can", () => {
  /** @type {Array<[string, Record<string, unknown>, string[]]>} */
  const cases = [
    ["a binary tree with literals", { expr: oneOf("lit", "neg", "add"), lit: { v: "number" }, neg: { of: "expr" }, add: { l: "expr", r: "expr" } }, []],
    ["no literal: every form holds an expr", { expr: oneOf("neg", "add"), neg: { of: "expr" }, add: { l: "expr", r: "expr" } }, ["D036 expr", "D036 neg", "D036 add"]],
    ["arguments in a list that may be empty", { call: { fn: "string", args: listOf("call") } }, []],
    ["arguments in a list that may not", { call: { fn: "string", args: listOf("call", { min: 1 }) } }, ["D036 call"]],
    ["bindings in a record", { scope: { names: recordOf("scope") } }, []],
    ["a union whose only end is in another union", { a: oneOf("b", { k: "a" }), b: oneOf({ leaf: "number" }, { k: "a" }) }, []],
    ["a required key that is the name or a list of it", { a: { k: oneOf("a", listOf("a")) } }, []],
    ["a required key whose every form needs the name", { a: { k: oneOf("a", listOf("a", { min: 1 })) } }, ["D036 a"]],
    ["a depth does not end it", { a: data({ next: "a" }, { depth: 3 }) }, ["D036 a"]],
    ["a shape that holds a loop and holds nothing of itself", { top: { x: "a" }, a: { next: "a" } }, ["D036 a"]],
    ["a loop of two that needs a third loop", { a: { n: "b" }, b: { "back?": "a", req: "c" }, c: { z: "c" } }, ["D036 c"]],
    ["two loops, neither of which ends by itself", { a: { x: "c", y: "b" }, b: { z: "a" }, c: { w: "c" } }, ["D036 a", "D036 b", "D036 c"]],
    ["names that are each other", { a: oneOf("b", "number"), b: oneOf("a", "string") }, ["D036 a", "D036 b"]],
  ];
  for (const [what, shapes, want] of cases) assert.deepEqual(refusedFor(shapes), want, what);
});

test("a long ring of shapes that cannot end is refused in time that does not grow with its cube", () => {
  // endsBut (cd5ba90) walked the whole ring from every name of it, for every name: an unending ring of 400 took
  // 4.8 s where the kit before took 12 ms (800: 35 s)
  const k = 300;
  const ring = Object.fromEntries(Array.from({ length: k }, (_, i) => [`n${i}`, { to: `n${(i + 1) % k}` }]));
  const started = performance.now();
  const { problems, recursive } = cannotStop(ring);
  assert.ok(performance.now() - started < 500, `cannotStop took ${(performance.now() - started).toFixed(0)} ms`);
  assert.equal(problems.length, k);
  assert.equal(recursive.size, k);
  assert.ok(problems.every((p) => p.code === "D036" && /every value of n\d+ holds another n\d+/.test(p.message)));
  // and the answers the walk gave are the ones it gives: a holder of the ring is not named, a ring that ends is not
  const held = cannotStop({ ...ring, top: { "more?": "top", first: "n0" } });
  assert.equal(held.problems.length, k);
  assert.ok(held.recursive.has("top"));
  assert.ok(!held.problems.some((p) => p.path.at(-1) === "top"));
  assert.deepEqual(cannotStop(Object.fromEntries(Array.from({ length: k }, (_, i) => [`n${i}`, { "to?": `n${(i + 1) % k}` }]))).problems, []);
});

test("sound: the record's form of a named value is told from the call's form at the same place", () => {
  // the call fits only the second form (a function is no string); its record, both lambdas text, ties and would be
  // read as the first. The two forms' named values are matched at the same places with other values.
  const shapes = { pair: oneOf({ f: "fn", g: "txt" }, { f: "txt", g: "fn" }), fn: { run: lambda("k") }, txt: { run: "string" } };
  const match = (/** @type {unknown} */ v) => { const o = found(); matchShape("pair", v, [0], o, undefined, envOf(shapes)); return refusals(o).map((e) => e.message); };
  assert.deepEqual(match({ f: { run: "() => 1" }, g: { run: "() => 2" } }), []);
  const mixed = match({ f: { run: "() => 1" }, g: { run: () => 2 } });
  assert.equal(mixed.length, 1);
  assert.match(mixed[0], /once its lambdas are text, as the record keeps them, it fits another of its forms/);
  assert.deepEqual(match({ f: { run: "plain text" }, g: { run: () => 2 } }), []);
});

test("sound: an expression nested to the per-name ceiling through its heaviest form builds, and one level more is B004", () => {
  const shapes = { expr: oneOf("lit", "neg", "call"), lit: { v: data("number", { min: 0 }) }, neg: { of: "expr" }, call: { fn: "string", args: recordOf(listOf("expr")) } };
  const g = oneSlot(shapes, data("expr"));
  const deep = (/** @type {number} */ n) => { /** @type {any} */ let v = { v: 1 }; for (let i = 1; i < n; i++) v = i % 2 ? { fn: "f", args: { x: [v, { v: 2 }] } } : { of: v }; return v; };
  assert.deepEqual(codes(g("d").body(deep(64)).check()), []);
  assert.deepEqual(g("d").body(deep(64)).build().body, deep(64));
  const ds = g("d").body(deep(65)).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /this expr is 65 deep, and an expr nests at most 64/);
});

test("sound: a self-holding opt() or rest() is D036 wherever it stands, and never a RangeError", () => {
  const o1 = opt(data("string"));
  o1.of = o1;
  const r1 = rest(data("string"));
  r1.spec = r1;
  const o2 = opt(data("string"));
  const r2 = rest(data("string"));
  o2.of = r2;
  r2.spec = o2;
  for (const spec of [o1, r1, o2, r2]) {
    for (const def of [{ doc: { opens: [name()], slots: { body: { kind: "decl", args: [spec] } } } }, { doc: { opens: [name()], slots: {} }, part: { parent: "doc", opens: [name(), spec], slots: {} } }]) {
      assert.throws(() => defineGrammar(plain(), { root: "doc", constructs: def }), (e) => e instanceof DefinitionError && e.diagnostics.some((d) => d.code === "D036" && /holds itself/.test(d.message)));
    }
  }
});
