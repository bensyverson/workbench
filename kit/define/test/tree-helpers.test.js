// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// Helpers for checks over a nested value (leaf IPlWVx; project/2026-11-29-tree-helpers-draft.md, provisional):
// ctx.nodes, ctx.error's at with a place inside the call, and ref(ns, { use }). Two languages: a document of boxes
// whose text flows are named, each flow poured into exactly one box (one shape holding itself), and a screen of
// bands and stacks (shapes that hold each other through a oneOf).
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, DefinitionError, BUILD_CODES, name, ref, data, opt, oneOf, listOf, run } from "../index.js";

const plain = () => defineDialect({ name: "plain" });
const lineHere = () => Number([...(new Error().stack ?? "").matchAll(/tree-helpers\.test\.js:(\d+)/g)][1]?.[1]);
/** @param {any[]} ds */
const codes = (ds) => ds.map((d) => d.code);
/** @param {Record<string, any>} def @param {any} [dialect] */
const refused = (def, dialect = plain()) => {
  try { defineGrammar(dialect, def); } catch (e) { assert.ok(e instanceof DefinitionError, String(e)); return e.diagnostics; }
  return [];
};

// ---- a document of boxes ----

/** @param {{ check?: Function, pageCheck?: Function, use?: string }} [o] */
const doc = (o = {}) => defineGrammar(plain(), { root: "doc",
  shapes: { box: { w: "number", "flow?": ref("flow", { use: o.use ?? "once" }), "inside?": listOf("box") } },
  constructs: { doc: { opens: [name()], ...(o.check ? { check: o.check } : {}), slots: {
    flow: { kind: "decl", args: [name("flow"), data({ font: "string" })] },
    page: { kind: "decl", args: [data("box")], ...(o.pageCheck ? { check: o.pageCheck } : {}) },
    sheet: { kind: "decl", args: [name("sheet"), data("box")], ...(o.pageCheck ? { check: o.pageCheck } : {}) },
    note: { kind: "decl", args: [ref("flow")] },
  } } } });

/** What a check saw of each node, in order. @param {any[]} into */
const seeing = (into) => (/** @type {any} */ _r, /** @type {any} */ ctx) => { for (const n of ctx.nodes("page")) into.push(n); };

test("ctx.nodes gives every value of a named shape in a slot's calls, parents first, in the order written", () => {
  const seen = [];
  const p = doc({ check: seeing(seen) })("d").flow("body", { font: "serif" }).flow("side", { font: "sans" })
    .page({ w: 100, inside: [{ w: 40, flow: "body" }, { w: 60, inside: [{ w: 30, flow: "side" }] }] })
    .page({ w: 50 });
  const record = p.build();
  assert.deepEqual(seen.map((n) => [n.shape, n.depth, n.value.w, n.parent === null ? null : n.parent.value.w]), [["box", 1, 100, null], ["box", 2, 40, 100], ["box", 2, 60, 100], ["box", 3, 30, 60], ["box", 1, 50, null]]);
  assert.equal(seen[3].value, record.page[0].inside[1].inside[0], "the value is the object the record holds");
  assert.equal(seen[3].parent, seen[2]);
  assert.deepEqual(seen[3].at, { slot: "page", index: 0, arg: 0, path: ["inside", 1, "inside", 0], address: "arg.d.page#0:0.inside[1].inside[0]" });
  assert.deepEqual(seen[4].at, { slot: "page", index: 1, arg: 0, path: [], address: "arg.d.page#1:0" });
});

test("in a slot's own check ctx.nodes() gives that call's nodes, and a name-keyed call's at carries its name", () => {
  const calls = [];
  const g = doc({ pageCheck: (call, ctx) => calls.push(ctx.nodes().map((n) => [n.value.w, n.at])) });
  g("d").page({ w: 1, inside: [{ w: 2 }] }).sheet("cover", { w: 3 }).check();
  assert.deepEqual(calls, [
    [[1, { slot: "page", index: 0, arg: 0, path: [], address: "arg.d.page#0:0" }], [2, { slot: "page", index: 0, arg: 0, path: ["inside", 0], address: "arg.d.page#0:0.inside[0]" }]],
    [[3, { slot: "sheet", name: "cover", arg: 1, path: [], address: "arg.d.sheet#0:1" }]],
  ]);
});

test("a call whose argument did not fit its shape gives no nodes, and the other calls still give theirs", () => {
  const seen = [];
  const ds = doc({ check: seeing(seen) })("d").page({ w: 1, inside: [{ w: "wide" }] }).page({ w: 2 }).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.deepEqual(seen.map((n) => n.value.w), [2]);
});

test("ctx.nodes names a slot of the construct being checked: none in a construct's check, or one it lacks, throws", () => {
  assert.throws(() => doc({ check: (_r, ctx) => ctx.nodes() })("d").check(), /ctx\.nodes takes the name of a slot/);
  assert.throws(() => doc({ check: (_r, ctx) => ctx.nodes("pages") })("d").check(), /ctx\.nodes\("pages"\): doc has no slot 'pages'/);
});

// ---- shapes that hold each other ----

const screen = (/** @type {Function} */ check, use = "atMostOnce") => defineGrammar(plain(), { root: "screen",
  shapes: {
    cell: oneOf("band", "stack", ref("widget", { use })),
    band: { across: listOf("cell") },
    stack: { down: listOf("cell") },
  },
  constructs: { screen: { opens: [name()], check, slots: {
    widget: { kind: "decl", args: [name("widget")] },
    layout: { kind: "decl", args: [data("cell")], once: true },
  } } } });

test("a value reached through a oneOf of named shapes is one node, with the shape of the branch it took; a ref's name is no node", () => {
  const seen = [];
  screen((_r, ctx) => seen.push(...ctx.nodes("layout")))("home").widget("clock").widget("mail")
    .layout({ down: ["clock", { across: ["mail", { down: [] }] }] }).build();
  assert.deepEqual(seen.map((n) => [n.shape, n.depth, n.at.path, n.parent?.shape ?? null]), [["stack", 1, [], null], ["band", 2, ["down", 1], "stack"], ["stack", 3, ["down", 1, "across", 1], "band"]]);
  assert.equal(seen[0].at.address, "arg.home.layout:0", "a once slot's address has no #n");
});

// ---- an error placed at a node ----

test("ctx.error with a node's at is placed at the call, and its message says the place inside it as B004 does", () => {
  const g = doc({ check: (_r, ctx) => { for (const n of ctx.nodes("page")) if (n.value.inside?.length === 0) ctx.error("E100", "a box that holds nothing", { at: n.at, tip: "remove inside" }); } });
  const p = g("d");
  const first = lineHere() + 1;
  p.page({ w: 1 });
  p.page({ w: 2, inside: [{ w: 3 }, { w: 4, inside: [] }] });
  const ds = p.check();
  assert.deepEqual(codes(ds), ["E100"]);
  assert.equal(ds[0].loc.start.line, first + 1);
  assert.equal(ds[0].message, "argument 1, key 'inside', item 2: a box that holds nothing");
  assert.deepEqual([ds[0].arg, ds[0].tip], [[0, "inside", 1], "remove inside"]);
});

test("an at written by hand takes arg and path; one with neither is placed as before; a malformed one throws with the code", () => {
  const at = (/** @type {any} */ a) => doc({ check: (_r, ctx) => ctx.error("E101", "here", { at: a }) })("d").page({ w: 1 }).sheet("cover", { w: 2, inside: [{ w: 3 }] }).check();
  assert.equal(at({ slot: "sheet", name: "cover", arg: 1, path: ["inside", 0, "w"] })[0].message, "argument 2, key 'inside', item 1, key 'w': here");
  assert.equal(at({ slot: "page", index: 0, arg: 0 })[0].message, "argument 1: here");
  assert.equal(at({ slot: "page" })[0].message, "here");
  assert.throws(() => at({ slot: "page", arg: -1 }), /E101: ctx\.error's at\.arg must be the argument's index/);
  assert.throws(() => at({ slot: "page", arg: 0, path: "inside" }), /E101: ctx\.error's at\.path must be a list of keys and indexes/);
  assert.throws(() => at({ slot: "page", path: ["w"] }), /E101: ctx\.error's at has a path and no arg/);
});

// ---- ref(ns, { use }) ----

test("B018 and B019 are build codes", () => {
  assert.match(BUILD_CODES.B018, /second time/);
  assert.match(BUILD_CODES.B019, /never/);
});

test("use: \"once\": each declared name used once builds; a ref without use counts toward neither", () => {
  const p = doc()("d").flow("body", { font: "serif" }).flow("side", { font: "sans" })
    .page({ w: 100, inside: [{ w: 40, flow: "body" }] }).page({ w: 50, flow: "side" }).note("body").note("body");
  assert.deepEqual(codes(p.check()), []);
});

test("use: \"once\": a second use is B018 at the second, saying where the first is", () => {
  const p = doc()("d").flow("body", { font: "serif" });
  const first = lineHere() + 1;
  p.page({ w: 100, inside: [{ w: 40, flow: "body" }] });
  p.page({ w: 50, inside: [{ w: 1 }, { w: 2, flow: "body" }] });
  const ds = p.check();
  assert.deepEqual(codes(ds), ["B018"]);
  assert.equal(ds[0].loc.start.line, first + 1);
  assert.equal(ds[0].message, `doc 'd', .page: argument 1, key 'inside', item 2, key 'flow': the flow 'body' is used a second time; its first use is in .page, argument 1, key 'inside', item 1, key 'flow' (line ${first})`);
  assert.match(ds[0].tip, /name each flow once/);
});

test("use: \"once\": a name never used is B019 at the call that declares it", () => {
  const p = doc()("d");
  const declared = lineHere() + 1;
  p.flow("body", { font: "serif" });
  p.flow("side", { font: "sans" }).page({ w: 1, flow: "side" }).note("body");
  const ds = p.check();
  assert.deepEqual(codes(ds), ["B019"]);
  assert.equal(ds[0].loc.start.line, declared);
  assert.equal(ds[0].message, "doc 'd', .flow: the flow 'body' is never used, and each flow is used exactly once");
  assert.match(ds[0].tip, /name 'body' where a flow is used once, or remove its declaration/);
});

test("use: \"atMostOnce\": an unused name builds, a second use is B018; a name that is not declared is B003 alone", () => {
  const g = screen(() => {});
  assert.deepEqual(codes(g("home").widget("clock").widget("mail").layout({ down: ["clock"] }).check()), []);
  assert.deepEqual(codes(g("home").widget("clock").layout({ down: ["clock", { across: ["clock"] }] }).check()), ["B018"]);
  assert.deepEqual(codes(g("home").widget("clock").layout({ down: ["clok", "clok"] }).check()), ["B003", "B003"]);
});

test("with name(ns, { within }), once is once per instance, and a name declared by an opening is refused at that opening", () => {
  const g = defineGrammar(plain(), { root: "doc", constructs: {
    doc: { opens: [name()], slots: {} },
    group: { parent: "doc", opens: [name()], slots: { order: { kind: "decl", args: [data(listOf(ref("part", { use: "once" })))], once: true } } },
    part: { parent: "group", opens: [name("part", { within: "group" })], slots: {} },
  } });
  const ok = g("d");
  ok.group("a").order(["x", "y"]).part("x").part("y");
  ok.group("b").order(["x"]).part("x");
  assert.deepEqual(codes(ok.check()), []);
  const bad = g("d");
  bad.group("a").order(["x", "x"]).part("x");
  const opened = lineHere() + 1;
  bad.group("b").order(["x"]).part("x").part("y");
  const ds = bad.check();
  assert.deepEqual(codes(ds), ["B018", "B019"]);
  assert.match(ds[0].message, /group 'a', \.order: argument 1, item 2: the part 'x' is used a second time; its first use is in \.order, argument 1, item 1/);
  assert.equal(ds[1].message, "part 'y': the part 'y' is never used in group 'b', and each part is used exactly once");
  assert.equal(ds[1].loc.start.line, opened);
});

test("an argument override is judged as the text would be: a name it uses a second time is B018", async () => {
  const text = `import { flows } from "${import.meta.url}";\nexport default ($) => flows("d").flow("body", { font: "serif" }).flow("side", { font: "sans" })\n  .page({ w: 1, flow: "body" })\n  .page({ w: 2, flow: "side" });\n`;
  const fn = (await import(`data:text/javascript;base64,${Buffer.from(text).toString("base64")}`)).default;
  assert.deepEqual(run(fn).diagnostics, []);
  const ds = run(fn, { args: { "d.page#1:0.flow": "body" } }).diagnostics;
  assert.deepEqual(codes(ds), ["B018", "B019"]);
});
export const flows = doc();

test("use is \"once\" or \"atMostOnce\", on a ref into a namespace a name() of the Grammar declares (D011)", () => {
  const bad = (/** @type {unknown} */ spec, /** @type {any} */ dialect) => refused({ root: "doc", constructs: { doc: { opens: [name()], slots: { flow: { kind: "decl", args: [name("flow")] }, s: { kind: "decl", args: [spec] } } } } }, dialect);
  assert.deepEqual(bad(ref("flow", { use: "once" })), []);
  assert.deepEqual(bad(opt(ref("flow", { use: "atMostOnce" }))), []);
  for (const use of ["twice", true, 1]) {
    const ds = bad(data(listOf(ref("flow", { use }))));
    assert.deepEqual(codes(ds), ["D011"], String(use));
    assert.match(ds[0].message, /ref\("flow", \{ use \}\): use is "once" or "atMostOnce"/);
  }
  const undeclared = bad(ref("column", { use: "once" }));
  assert.deepEqual(codes(undeclared), ["D011"]);
  assert.match(undeclared[0].message, /ref\("column", \{ use \}\): no name\("column"\) of this Grammar declares a column, so the kit cannot count its uses/);
  const withIn = defineDialect({ name: "p", ports: { in: { tap: { seam: "Event<{ n: f64 }>", note: "a tap" } } } });
  const input = bad(ref("in", { use: "once" }), withIn);
  assert.ok(input.length >= 1 && input.every((d) => d.code === "D011"), JSON.stringify(input));
});
