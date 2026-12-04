// A struct's optional key read as a member is possibly empty, as it is by destructuring (job ge1VBn). Until then
// `<value>.<key>` was typed as present: it lowered clean and gave undefined in a field declared f64. The Environment
// is a surveyed optics element, no founding workbench's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerLambda, lowerProgram } from "../index.js";
import { run } from "../../interp/index.js";
import { emitKernel, emitHelpers, instantiate } from "../../emit/js/index.js";
import { verify } from "../../ir/verify.js";

/** @import { Type, Kernel } from "../../ir/ir.js" */
/** @import { Environment, SlotDecl } from "../environment.js" */

/** @type {Type} */
const GLASS = { struct: { v: "f64" } };
/** @type {Type} */
const SURF = { struct: { radius: "f64", t: "f64", glass: GLASS, rings: { list: "f64", max: 3 }, lit: "bool" }, optional: ["t", "glass", "rings", "lit"] };
/** @type {Type} */
const THIN = { struct: { radius: "f64", t: "f64" }, optional: ["t"] };
/** @type {Type} */
const FULL = { struct: { radius: "f64", t: "f64" } };

/** @param {Type[]} params @param {Type} returns @returns {SlotDecl} */
const pure = (params, returns) => ({ params, returns, space: "calc", forbid: [] });

/** @type {Record<string, SlotDecl>} */
const SLOTS = {
  one: pure([SURF], "f64"),
  flag: pure([SURF], "bool"),
  many: pure([{ list: SURF, max: 4 }], "f64"),
  holes: pure([{ list: { opt: GLASS }, max: 4 }], "f64"),
  panes: pure([{ list: GLASS, max: 4 }], "f64"),
  maybe: pure([{ opt: SURF }], "f64"),
  held: pure([{ struct: { s: SURF, all: { list: SURF, max: 2 } } }], "f64"),
  whole: pure([THIN], FULL),
  keep: pure([THIN], THIN),
  pick: pure([THIN, "bool"], "f64"),
  list: pure([{ list: THIN, max: 2 }], { list: FULL, max: 2 }),
  loose: pure([THIN], { struct: { radius: "f64", t: { opt: "f64" } } }),
};

/** @type {Environment} */
const optics = {
  name: "optics",
  objects: {},
  queries: ["filter", "find", "some", "every", "reduce"],
  globals: {},
  slot: ({ kind }) => (kind === "helper" ? { params: [], inferParams: true, returns: "infer", space: "calc", forbid: [] } : kind === "const" ? pure([], "f64") : SLOTS[kind]),
};
/** @type {Environment} */
const bare = { ...optics, queries: [] };

/** @param {string} kind @param {string} src @param {Environment} [env] */
const lower = (kind, src, env = optics) => lowerLambda(env, src, { id: `s.${kind}`, kind, on: "s" });
/** @param {{ diagnostics: Array<{ code: string }> }} r */
const codes = (r) => r.diagnostics.map((d) => d.code);

/** Runs a Kernel on the interpreter and as emitted JS; asserts they agree and returns the value. @param {Kernel} k @param {unknown[]} inputs */
function both(k, inputs) {
  assert.deepEqual(verify(k), [], "the kernel verifies");
  const fromInterp = run(k, structuredClone(inputs));
  const fromJs = instantiate(emitKernel(k))(...structuredClone(inputs));
  assert.deepEqual(fromJs, fromInterp, "emitted JS and the interpreter agree");
  return fromInterp;
}

/** Lowers, asserts no diagnostics, and runs on each input. @param {string} kind @param {string} src @param {Array<[unknown[], unknown]>} cases */
function runs(kind, src, cases) {
  const r = lower(kind, src);
  assert.deepEqual(r.diagnostics.map((d) => `${d.code} ${d.message}`), [], src);
  assert.ok(r.kernel);
  for (const [inputs, want] of cases) assert.deepEqual(both(/** @type {Kernel} */ (r.kernel), inputs), want, `${src} on ${JSON.stringify(inputs)}`);
}

/**
 * Asserts one diagnostic of `code` whose tip matches `tip`.
 * @param {string} kind @param {string} src @param {string} code @param {RegExp} tip @param {Environment} [env]
 */
function refused(kind, src, code, tip, env = optics) {
  const r = lower(kind, src, env);
  assert.deepEqual(codes(r), [code], `${src}: ${r.diagnostics.map((d) => d.message).join(" / ")}`);
  assert.match(r.diagnostics[0].tip ?? "", tip, src);
  assert.equal(r.kernel, null);
}

const BARE = { radius: 5 };
const FILLED = { radius: 5, t: 0, glass: { v: 2 }, rings: [4], lit: true };

test("a member read of an optional key is not a value: it is refused, with the fix that works", () => {
  refused("one", "(s) => s.t", "L003", /s\.t \?\? <default>/);
  refused("one", "(s) => { const t = s.t; return t; }", "L003", /t \?\? <default>.*if \(t != null\)/);
  refused("one", "(s) => s.t + 1", "L003", /s\.t \?\? <default>.*const found = s\.t/);
  refused("one", "(s) => -s.t", "L003", /s\.t \?\? <default>/);
  refused("flag", "(s) => s.lit", "L003", /s\.lit \?\? <default>/);
  refused("flag", "(s) => { if (s.lit) return true; return false; }", "L003", /\(s\.lit \?\? false\)/);
  runs("one", "(s) => s.radius", [[[BARE], 5]]);
});

test("`??` takes a member read of an optional key: absent gives the default, a present 0 stays", () => {
  runs("one", "(s) => s.t ?? 7", [[[BARE], 7], [[FILLED], 0], [[{ radius: 1, t: null }], 7]]);
  runs("one", "(s) => (s.t ?? 7) + 1", [[[BARE], 8]]);
  runs("flag", "(s) => s.lit ?? false", [[[BARE], false], [[FILLED], true]]);
});

test("`!= null` and `== null` check a member read of an optional key", () => {
  runs("flag", "(s) => s.t != null", [[[BARE], false], [[FILLED], true]]);
  runs("flag", "(s) => s.t == null", [[[BARE], true], [[FILLED], false]]);
  runs("one", "(s) => { const t = s.t; if (t == null) return -1; return t + 1; }", [[[BARE], -1], [[FILLED], 1]]);
  runs("one", "(s) => s.t != null ? s.t ?? 0 : -1", [[[BARE], -1], [[FILLED], 0]]);
  refused("one", "(s) => s.t != null ? s.t : -1", "L003", /const found = s\.t; if \(found != null\)/);
});

test("`!== null` on an optional key narrows nothing", () => {
  refused("one", "(s) => { const t = s.t; if (t !== null) return t; return 0; }", "L003", /if \(t != null\)/);
});

test("a member of an optional key's value needs the key checked first, and the tip's check narrows", () => {
  refused("one", "(s) => s.glass.v", "L008", /const found = s\.glass; if \(found != null\)/);
  refused("one", "(s) => s.rings.length", "L008", /const found = s\.rings/);
  refused("one", "(s) => s.rings[0] ?? 0", "L008", /const found = s\.rings/);
  runs("one", "(s) => { const g = s.glass; if (g == null) return 0; return g.v; }", [[[BARE], 0], [[FILLED], 2]]);
  runs("one", "(s) => { const found = s.rings; if (found != null) { return found.length; } return 0; }", [[[BARE], 0], [[FILLED], 1]]);
});

test("L008's tip for a name that cannot narrow (a parameter, a let) says to bind a const", () => {
  refused("maybe", "(s) => s.radius", "L008", /const found = s; if \(found != null\)/);
  refused("one", "(s) => { let g = s.glass; return g.v; }", "L008", /const found = g; if \(found != null\)/);
  refused("one", "(s) => { const g = s.glass; return g.v; }", "L008", /if \(g == null\) return <value>;/);
  runs("maybe", "(s) => { const found = s; if (found != null) { return found.radius; } return 0; }", [[[null], 0], [[BARE], 5]]);
});

test("every way to reach the key reads it as possibly empty: index, loop, for…of, destructuring, nesting", () => {
  refused("many", "(xs) => { const x = xs[0]; if (x == null) return 0; return x.t; }", "L003", /x\.t \?\? <default>/);
  refused("many", "(xs) => { let n = 0; for (let i = 0; i < xs.length; i++) n += xs[i].t; return n; }", "L003", /xs\[i\]\.t \?\? <default>/);
  refused("many", "(xs) => { let n = 0; for (const x of xs) n += x.t; return n; }", "L003", /x\.t \?\? <default>/);
  refused("held", "(h) => h.s.t", "L003", /h\.s\.t \?\? <default>/);
  refused("held", "(h) => { for (const x of h.all) return x.t; return 0; }", "L003", /x\.t \?\? <default>/);
  refused("maybe", "(s) => { const v = s; if (v == null) return 0; return v.t; }", "L003", /v\.t \?\? <default>/);
  refused("one", "(s) => { const { t } = s; return t; }", "L003", /t \?\? <default>/);
  const two = [[{ radius: 1 }, { radius: 1, t: 3 }]];
  runs("many", "(xs) => { let n = 0; for (let i = 0; i < xs.length; i++) n += xs[i].t ?? 10; return n; }", [[two, 13]]);
  runs("many", "(xs) => { let n = 0; for (const x of xs) n += x.t ?? 10; return n; }", [[two, 13]]);
  runs("held", "(h) => h.s.t ?? 9", [[[{ s: BARE, all: [] }], 9]]);
});

test("a query callback reads an optional key as possibly empty", () => {
  refused("many", "(xs) => xs.reduce((n, x) => n + x.t, 0)", "L003", /x\.t \?\? <default>/);
  refused("many", "(xs) => xs.filter((x) => x.t > 0).length", "L003", /x\.t \?\? <default>/);
  runs("many", "(xs) => xs.reduce((n, x) => n + (x.t ?? 10), 0)", [[[[{ radius: 1 }, { radius: 1, t: 3 }]], 13]]);
  runs("many", "(xs) => xs.filter((x) => x.t != null).length", [[[[{ radius: 1 }, { radius: 1, t: 3 }]], 1]]);
});

test("a helper's parameter and result carry the key as possibly empty", () => {
  const program = (/** @type {string} */ src, /** @type {string} */ helper) => lowerProgram(optics, [{ src, slot: { id: "s.one", kind: "one", on: "s" } }], [{ name: "thick", kind: "fn", src: helper }]);
  const result = program("(s) => thick(s)", "(x) => x.t");
  assert.deepEqual(codes(result.results[0]), ["L003"]);
  assert.match(result.results[0].diagnostics[0].tip ?? "", /thick\(s\) \?\? <default>/);
  const inside = program("(s) => thick(s)", "(x) => x.t + 1");
  assert.deepEqual(codes(inside.helpers[0].result), ["L003"]);
  const good = program("(s) => thick(s)", "(x) => x.t ?? 4");
  assert.deepEqual([...codes(good.results[0]), ...codes(good.helpers[0].result)], []);
  const k = /** @type {Kernel} */ (good.results[0].kernel);
  const h = /** @type {Kernel} */ (good.helpers[0].result.kernel);
  assert.equal(run(k, [BARE], { helpers: { thick: h } }), 4);
  assert.equal(instantiate(emitKernel(k), emitHelpers([emitKernel(h)]))(BARE), 4);
});

test("a record that may lack a key is no record that has it", () => {
  refused("whole", "(s) => s", "L003", /'t' may be absent.*t: s\.t \?\? <default>/);
  refused("list", "(xs) => xs", "L003", /Give it a/);
  runs("whole", "(s) => ({ radius: s.radius, t: s.t ?? 1 })", [[[BARE], { radius: 5, t: 1 }]]);
  runs("keep", "(s) => s", [[[BARE], BARE]]);
  // an absent key reads as empty, so it fits a key declared possibly empty
  runs("loose", "(s) => s", [[[BARE], BARE]]);
  refused("whole", "(s) => ({ radius: s.radius, t: s.t })", "L003", /s\.t \?\? <default>/);
});

test("a ternary of a record with the key and one that may lack it may lack it, in either order", () => {
  for (const src of [
    "(s, c) => { const x = c ? s : { radius: 1, t: 2 }; return x.t; }",
    "(s, c) => { const x = c ? { radius: 1, t: 2 } : s; return x.t; }",
  ]) refused("pick", src, "L003", /x\.t \?\? <default>/);
  runs("pick", "(s, c) => { const x = c ? { radius: 1, t: 2 } : s; return x.t ?? 8; }", [[[BARE, true], 2], [[BARE, false], 8]]);
});

test("an item read by index can be destructured once checked, and an unchecked one is told to check", () => {
  runs("many", "(xs) => { let n = 0; for (let i = 0; i < xs.length; i++) { const x = xs[i]; if (x == null) continue; const { radius } = x; n += radius; } return n; }", [[[[BARE, BARE]], 10]]);
  runs("many", "(xs) => { let n = 0; for (let i = 0; i < xs.length; i++) { const { radius } = xs[i]; n += radius; } return n; }", [[[[BARE, BARE]], 10]]);
  refused("many", "(xs) => { const { radius } = xs[0]; return radius; }", "L003", /may be empty.*const found = /);
  refused("one", "(s) => { const { v } = s.glass; return v; }", "L003", /const found = /);
});

test("a pattern nested in a pattern over an absent key is told to name that part first", () => {
  refused("one", "(s) => { const { glass: { v } } = s; return v; }", "L003", /^It may be empty.*bind that part to a name.*const \{ <key>: found \}/);
  runs("one", "(s) => { const { glass: found } = s; if (found != null) { const { v } = found; return v; } return 0; }", [[[FILLED], 2], [[BARE], 0]]);
});

test("a pattern in a loop binding or in a list pattern is told to put a name where it stands, not a key", () => {
  const tip = /^It may be empty.*put a name where this part stands.*if \(found != null\) \{ … take found apart/;
  refused("holes", "(xs) => { for (const { v } of xs) return v; return 0; }", "L003", tip);
  refused("panes", "(xs) => { const [{ v }] = xs; return v; }", "L003", tip);
  runs("holes", "(xs) => { for (const found of xs) { if (found != null) { const { v } = found; return v; } } return 0; }", [[[[null, { v: 3 }]], 3]]);
  runs("panes", "(xs) => { const [found] = xs; if (found != null) { const { v } = found; return v; } return 0; }", [[[[{ v: 3 }]], 3], [[[]], 0]]);
});

test("the default a tip offers is parenthesized, so pasted into the expression it keeps its meaning", () => {
  refused("one", "(s) => s.t + 1", "L003", /give a default, \(s\.t \?\? <default>\)/);
  runs("one", "(s) => (s.t ?? 0) + 1", [[[{ radius: 1, t: 5 }], 6], [[BARE], 1]]);
});

test("for…of over a possibly-empty list is told to check it", () => {
  refused("one", "(s) => { for (const r of s.rings) return r; return 0; }", "L003", /const found = s\.rings; if \(found != null\)/);
  runs("one", "(s) => { const found = s.rings; if (found != null) { for (const r of found) return r; } return 0; }", [[[FILLED], 4], [[BARE], 0]]);
});

test("L005 in a language with no queries names no empty list of places", () => {
  const tip = (/** @type {string} */ src, /** @type {Environment} */ env) => lower("many", src, env).diagnostics.find((d) => d.code === "L005")?.tip ?? "";
  for (const src of ["(xs) => xs.filter((x) => true).length", "(xs) => xs.length.toString((x) => x)"]) {
    assert.doesNotMatch(tip(src, bare), /only in \./, src);
    assert.match(tip(src, bare), /no list operation that takes a callback.*for \(const x of/, src);
  }
  assert.match(tip("(xs) => xs.length.toString((x) => x)", optics), /only in filter, find/);
  runs("many", "(xs) => { let n = 0; for (const x of xs) { n += x.radius; } return n; }", [[[[BARE, BARE]], 10]]);
});
