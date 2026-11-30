// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// Named shapes (leaf jA3o7s; project/2026-11-29-recursive-shape-draft.md): a Grammar's `shapes` names a shape, a
// named shape may hold itself, and a tree is a nested literal at the call. Two languages stand for the two forms:
// a sheet of panels (one shape holding a list of itself, with an optional ref to a named ink) and a screen of
// bands and stacks (shapes holding each other through a oneOf with a ref leaf).
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, DefinitionError, exact, name, ref, data, opt, lambda, oneOf, listOf, recordOf, enumOf, run, siteOf } from "../index.js";

const plain = () => defineDialect({ name: "plain" });

/** @param {any[]} ds */
const codes = (ds) => ds.map((d) => d.code);

/** The problems defineGrammar refuses a definition with, or none. @param {Record<string, any>} def @param {any} [dialect] */
const refused = (def, dialect = plain()) => {
  try { defineGrammar(dialect, def); } catch (e) { assert.ok(e instanceof DefinitionError, String(e)); return e.diagnostics; }
  return [];
};

/** A Grammar of one once slot `.body(<value of "node">)`, with these shapes. @param {Record<string, unknown>} shapes @param {unknown} [arg] */
const withShapes = (shapes, arg = data("node")) => ({ root: "doc", shapes, constructs: { doc: { opens: [name()], slots: { body: { kind: "decl", args: [arg], once: true } } } } });

// ---- a sheet of panels: one shape that holds a list of itself ----

const PANEL = { width: data("number", { min: 0, max: 100 }), "ink?": ref("ink"), "inside?": listOf("panel") };
/** @param {unknown} [panel] */
const sheet = (panel = PANEL) => defineGrammar(plain(), { root: "sheet", shapes: { panel }, constructs: { sheet: { opens: [name()], slots: {
  ink: { kind: "decl", args: [name("ink"), data({ hue: "string" })] },
  body: { kind: "decl", args: [data("panel")], once: true },
} } } });

const PANELS = () => ({ width: 90, inside: [
  { width: 10, ink: "navy" },
  { width: 60, inside: [
    { width: 30 },
    { width: 20, ink: "navy", inside: [{ width: 5 }, { width: 7, ink: "navy" }] },
  ] },
] });

test("a shape that holds a list of itself builds, and the record holds the value as written", () => {
  const p = sheet()("s").ink("navy", { hue: "blue" }).body(PANELS());
  assert.deepEqual(codes(p.check()), []);
  assert.deepEqual(p.build().body, PANELS(), "no key, tag or id is added, and an omitted optional key is absent");
});

test("a ref inside a nested value resolves forward as well as backward, and a misspelled one is B003 with a did-you-mean", () => {
  assert.deepEqual(codes(sheet()("s").body(PANELS()).ink("navy", { hue: "blue" }).check()), []);
  const tree = PANELS();
  tree.inside[1].inside[1].inside[1].ink = "nvay";
  const ds = sheet()("s").ink("navy", { hue: "blue" }).body(tree).check();
  assert.deepEqual(codes(ds), ["B003"]);
  assert.match(ds[0].message, /key 'inside', item 2, key 'inside', item 2, key 'inside', item 2, key 'ink': there is no ink 'nvay'\. Did you mean 'navy'\?/);
});

test("a wrong value deep in a named shape is one B004 naming the innermost place", () => {
  const tree = PANELS();
  tree.inside[1].inside[1].inside[0].width = "5";
  const ds = sheet()("s").ink("navy", { hue: "blue" }).body(tree).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.equal(ds[0].message, `sheet 's', .body: argument 1, key 'inside', item 2, key 'inside', item 2, key 'inside', item 1, key 'width': expected a number, got "5"`);
});

// ---- a screen of bands and stacks: shapes that hold each other through a oneOf, with a ref leaf ----

const SCREEN_SHAPES = () => ({
  cell: oneOf("band", "stack", ref("widget")),
  band: { across: listOf("cell"), "gap?": data("number", { min: 0, max: 50 }) },
  stack: { down: listOf("cell"), "gap?": data("number", { above: 0, below: 20 }) },
});
/** @param {Record<string, unknown>} [shapes] */
const screen = (shapes = SCREEN_SHAPES()) => defineGrammar(plain(), { root: "screen", shapes, constructs: { screen: { opens: [name()], slots: {
  widget: { kind: "decl", args: [name("widget"), data({ title: "string" })] },
  layout: { kind: "decl", args: [data("cell")], once: true },
} } } });
const widgets = (/** @type {any} */ g) => g("home").widget("clock", { title: "Clock" }).widget("mail", { title: "Mail" }).widget("feed", { title: "Feed" });

const LAYOUT = () => ({ down: [
  { across: ["clock", { down: ["mail", { across: ["feed", "clock"], gap: 4 }], gap: 6 }], gap: 12 },
  "clock",
] });

test("two shapes that hold each other through a oneOf build, and the record holds the value as written", () => {
  const p = widgets(screen()).layout(LAYOUT());
  assert.deepEqual(codes(p.check()), []);
  assert.deepEqual(p.build().layout, LAYOUT());
});

test("a leaf that names nothing declared is B003 at its place in the nested value", () => {
  const tree = LAYOUT();
  tree.down[0].across[1].down[0] = "mial";
  const ds = widgets(screen()).layout(tree).check();
  assert.deepEqual(codes(ds), ["B003"]);
  assert.match(ds[0].message, /key 'down', item 1, key 'across', item 2, key 'down', item 1: there is no widget 'mial'\. Did you mean 'mail'\?/);
});

test("a misfit under a oneOf of named shapes is one B004 at the innermost place, the same length at any depth", () => {
  const shallow = LAYOUT(), deep = LAYOUT();
  shallow.down[0].gap = "wide";
  deep.down[0].across[1].down[1].gap = "wide";
  const a = widgets(screen()).layout(shallow).check(), b = widgets(screen()).layout(deep).check();
  assert.deepEqual([codes(a), codes(b)], [["B004"], ["B004"]]);
  assert.equal(a[0].message, `screen 'home', .layout: argument 1, key 'down', item 1, key 'gap': expected a number, got "wide"`);
  assert.equal(b[0].message, `screen 'home', .layout: argument 1, key 'down', item 1, key 'across', item 2, key 'down', item 2, key 'gap': expected a number, got "wide"`);
  assert.doesNotMatch(b[0].message, /nearest/);
});

test("a value that fits one branch but for one field is told that field: a key the branch does not take, a bound it breaks", () => {
  const extra = LAYOUT();
  extra.down[0].across[1].margin = 3;
  const a = widgets(screen()).layout(extra).check();
  assert.deepEqual(codes(a), ["B004"]);
  assert.equal(a[0].message, "screen 'home', .layout: argument 1, key 'down', item 1, key 'across', item 2: has the key 'margin', which this shape does not take (it takes 'down', 'gap'?)");
  const out = LAYOUT();
  out.down[0].across[1].gap = 20;
  const b = widgets(screen()).layout(out).check();
  assert.deepEqual(codes(b), ["B004"]);
  assert.match(b[0].message, /item 2, key 'gap': 20 is not below 20$/);
});

test("a value of no branch's kind lists the forms by their names, once", () => {
  const tree = LAYOUT();
  tree.down[0].across[1].down[1] = 5;
  const ds = widgets(screen()).layout(tree).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /key 'down', item 2: fits none of its 3 forms: band \| stack \| ref$/);
});

// ---- where a shape name is written ----

test("a shape name stands wherever a kit shape name may: data, listOf, recordOf, oneOf, an object key, an opening", () => {
  const g = defineGrammar(plain(), { root: "doc", shapes: { tint: { hue: "string", "under?": "tint" }, size: data("number", { min: 1 }) }, constructs: {
    doc: { opens: [name(), opt(data("tint"))], slots: {
      list: { kind: "decl", args: [data(listOf("tint"))], once: true },
      map: { kind: "decl", args: [data(recordOf("tint"))], once: true },
      either: { kind: "decl", args: [data(oneOf("tint", "string"))] },
      keyed: { kind: "decl", args: [data({ top: "tint", n: "size" })], once: true },
    } },
  } });
  const p = g("d", { hue: "red" }).list([{ hue: "a", under: { hue: "b" } }]).map({ k: { hue: "c" } }).either("x").either({ hue: "d" }).keyed({ top: { hue: "e" }, n: 2 });
  assert.deepEqual(codes(p.check()), []);
  const r = p.build();
  assert.deepEqual([r.arg1, r.list, r.map, r.either, r.keyed], [{ hue: "red" }, [{ hue: "a", under: { hue: "b" } }], { k: { hue: "c" } }, ["x", { hue: "d" }], { top: { hue: "e" }, n: 2 }]);
  const ds = g("d").keyed({ top: { hue: "e" }, n: 0 }).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /key 'n': 0 is below its min, 1/, "a named number keeps its bounds");
});

test("a name that is not declared is D011 with a did-you-mean over the Grammar's own names", () => {
  const ds = refused(withShapes({ node: { "kids?": listOf("nodee") } }));
  assert.deepEqual(codes(ds), ["D011"]);
  assert.match(ds[0].message, /shape 'node', key 'kids\?': 'nodee' is not a shape name\. Did you mean 'node'\?/);
  assert.deepEqual(ds[0].path, ["shapes", "node"]);
});

test("shapes is an object of shapes under identifiers of the author's, none of them a kit shape name (D011)", () => {
  assert.deepEqual(codes(refused({ ...withShapes({}), shapes: ["node"] })), ["D011", "D011"], "the list, and the name nothing declares");
  const kit = refused(withShapes({ node: { n: "number" }, number: { n: "number" } }));
  assert.deepEqual(codes(kit), ["D011"]);
  assert.match(kit[0].message, /'number' is a kit shape name/);
  const spaced = refused(withShapes({ node: { n: "number" }, "my node": "string" }));
  assert.deepEqual(codes(spaced), ["D011"]);
  assert.match(spaced[0].message, /'my node' is not an identifier/);
  assert.deepEqual(refused(withShapes({ node: { n: "number" }, $spare_1: "string" })), []);
});

test("name() inside a named shape is refused as it is in any shape (D011), and a lambda's convention is checked there (D009)", () => {
  assert.deepEqual(codes(refused(withShapes({ node: { id: name("node"), "kids?": listOf("node") } }))), ["D011"]);
  assert.deepEqual(codes(refused(withShapes({ node: { f: lambda("nowhere"), "kids?": listOf("node") } }))), ["D009"]);
});

// ---- D036: a shape that cannot stop ----

test("D036, no value ends: a required key, shapes that need each other, a list that needs an item", () => {
  for (const shapes of [
    { node: { next: "node" } },
    { node: { next: "other" }, other: { back: "node", "n?": "number" } },
    { node: { kids: listOf("node", { min: 1 }) } },
    { node: oneOf({ left: "node" }, { right: "node" }) },
  ]) {
    const ds = refused(withShapes(shapes));
    assert.ok(ds.length >= 1 && ds.every((d) => d.code === "D036"), JSON.stringify(ds));
    assert.match(ds[0].message, /shape 'node': every value of node holds another node, so no value of it ends/);
    assert.match(ds[0].tip, /make the key optional \("<key>\?"\), hold it in listOf, or give its oneOf a branch without node/);
    assert.deepEqual(ds[0].path, ["shapes", "node"]);
  }
});

test("D036, no value ends: only the shapes of the loop are named, not one that merely holds them", () => {
  const ds = refused(withShapes({ node: { inner: "loop" }, loop: { next: "loop" } }));
  assert.deepEqual(ds.map((d) => [d.code, d.path[1]]), [["D036", "loop"]]);
});

test("each way a shape stops is accepted: an optional key, a list, a record, a oneOf branch without it", () => {
  for (const node of [{ "next?": "node" }, { kids: listOf("node") }, { by: recordOf("node") }, oneOf({ left: "node" }, "number"), listOf("node")]) {
    assert.deepEqual(refused(withShapes({ node })), [], JSON.stringify(node));
  }
  assert.deepEqual(refused(withShapes({ node: { next: "other" }, other: { "back?": "node" } })), []);
});

test("D036, nothing in between: a shape that is itself, alone, as a oneOf branch, or through another name", () => {
  for (const shapes of [
    { node: "node" },
    { node: oneOf("node", "string") },
    { node: data("node") },
    { node: oneOf("other", "number"), other: oneOf("string", "node") },
  ]) {
    const ds = refused(withShapes(shapes));
    assert.ok(ds.length >= 1 && ds.every((d) => d.code === "D036"), JSON.stringify(ds));
    assert.match(ds[0].message, /shape 'node' is itself/);
    assert.match(ds[0].message, /no key or list in between/);
    assert.match(ds[0].tip, /put "node" under a key or in listOf/);
  }
});

test("D036, a JavaScript shape object that holds itself, where the kit overflowed its stack", () => {
  const node = { size: "number" };
  node.items = listOf(node);
  const a = refused(withShapes({}, data(node)));
  assert.deepEqual(codes(a), ["D036"]);
  assert.match(a[0].message, /slot 'doc\.body', args, argument 1, key 'items': this shape object holds itself/);
  assert.match(a[0].tip, /declare it in shapes and name it/);

  const branch = {};
  branch.items = listOf(oneOf("string", branch));
  assert.deepEqual(codes(refused(withShapes({}, data(branch)))), ["D036"]);

  const tag = listOf("number");
  tag.of = oneOf("number", tag);
  assert.deepEqual(codes(refused(withShapes({}, data(tag)))), ["D036"]);

  const named = { "kids?": null };
  named["kids?"] = listOf(named);
  assert.deepEqual(codes(refused(withShapes({ node: named }))), ["D036"]);

  const opening = { hue: ref("ink") };
  opening.more = recordOf(opening);
  assert.deepEqual(codes(refused({ root: "doc", constructs: { doc: { opens: [name(), data(opening)], slots: { ink: { kind: "decl", args: [name("ink")] } } } } })), ["D036"]);
});

test("one shape object used in two places is not a shape that holds itself", () => {
  const leaf = { n: "number" };
  assert.deepEqual(refused(withShapes({ node: { a: leaf, b: leaf, "kids?": listOf("node") } }, data({ x: leaf, y: leaf, z: "node" }))), []);
});

// ---- the checks that read through a name ----

test("the Grammar's checks read through a shape name: a lambda in an opening (D019), a ref outside its scope (D011), a ref(\"in\") with no inputs (D031)", () => {
  const withLambda = defineDialect({ name: "tiny", numberType: "f64", text: () => "", spaces: { s: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: { k: { params: [], returns: "f64", space: "s" } } });
  const d019 = refused({ root: "doc", shapes: { node: { "f?": lambda("k"), "kids?": listOf("node") } }, constructs: { doc: { opens: [name(), data("node")], slots: {} } } }, withLambda);
  assert.deepEqual(codes(d019), ["D019"]);

  const scoped = refused({ root: "doc", shapes: { node: { "of?": ref("part"), "kids?": listOf("node") } }, constructs: {
    doc: { opens: [name()], slots: { tree: { kind: "decl", args: [data("node")] } } },
    group: { parent: "doc", opens: [name()], slots: { part: { kind: "decl", args: [name("part", { within: "group" })] } } },
  } });
  assert.deepEqual(codes(scoped), ["D011"]);
  assert.match(scoped[0].message, /ref\("part"\) stands outside every group/);

  const d031 = refused({ root: "doc", shapes: { node: { "on?": ref("in"), "kids?": listOf("node") } }, constructs: { doc: { opens: [name()], slots: { tree: { kind: "decl", args: [data("node")] } } } } }, withLambda);
  assert.deepEqual(codes(d031), ["D031"]);
});

test("a lambda inside a nested value is recorded as its source text and lowered, each by its order in the call", () => {
  const d = defineDialect({ name: "tiny", numberType: "f64", text: () => "", spaces: { s: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: { k: { params: [], returns: "f64", space: "s" } } });
  const g = defineGrammar(d, { root: "doc", shapes: { node: { "f?": lambda("k"), "kids?": listOf("node") } }, constructs: { doc: { opens: [name()], slots: { tree: { kind: "decl", args: [data("node")], once: true } } } } });
  const r = g("d").tree({ f: () => 1, kids: [{ kids: [{ f: () => 2 }] }, { f: "() => 3" }] }).build();
  assert.deepEqual(r.tree, { f: "() => 1", kids: [{ kids: [{ f: "() => 2" }] }, { f: "() => 3" }] });
  const low = g.lower(r);
  assert.deepEqual(low.diagnostics, []);
  assert.equal(low.lambdas.length, 3);
});

// ---- depth ----

/** A panel nested `n` deep. @param {number} n @returns {any} */
const nested = (n) => (n <= 1 ? { width: 1 } : { width: 1, inside: [nested(n - 1)] });

test("depth: a value as deep as the shape's depth builds, one deeper is B004 naming the place and the bound", () => {
  const g = sheet(data(PANEL, { depth: 3 }));
  assert.deepEqual(codes(g("s").body(nested(3)).check()), []);
  const ds = g("s").body(nested(4)).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.equal(ds[0].message, "sheet 's', .body: argument 1, key 'inside', item 1, key 'inside', item 1, key 'inside', item 1: this panel is 4 deep, and a panel nests at most 3 (depth: 3)");
  assert.equal(ds[0].tip, "move it up a level, or raise depth in the Grammar's shapes");
});

test("depth is counted per shape name: shapes that hold each other count one level per value of that name", () => {
  const shapes = SCREEN_SHAPES();
  shapes.band = data(shapes.band, { depth: 2 });
  const g = screen(shapes);
  // band > stack > band is a band 2 deep, with a stack and three cells between
  assert.deepEqual(codes(widgets(g).layout({ across: [{ down: [{ across: ["clock"] }, { down: [{ down: ["mail"] }] }] }] }).check()), []);
  const ds = widgets(g).layout({ across: [{ down: [{ across: [{ down: ["feed", { across: ["clock"] }] }] }] }] }).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.equal(ds[0].message, "screen 'home', .layout: argument 1, key 'across', item 1, key 'down', item 1, key 'across', item 1, key 'down', item 2: this band is 3 deep, and a band nests at most 2 (depth: 2)");
});

test("too deep is said only of a value that is otherwise that shape", () => {
  const shapes = SCREEN_SHAPES();
  shapes.band = data(shapes.band, { depth: 1 });
  const ds = widgets(screen(shapes)).layout({ across: [5] }).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.doesNotMatch(ds[0].message, /deep/);
  assert.match(ds[0].message, /key 'across', item 1: fits none of its 3 forms: band \| stack \| ref$/);
});

test("the kit's ceiling: 64 levels of one named shape build, the 65th is B004 saying the kit's limit", () => {
  assert.deepEqual(codes(sheet()("s").body(nested(64)).check()), []);
  const ds = sheet()("s").body(nested(65)).check();
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(ds[0].message, /: this panel is 65 deep, and a panel nests at most 64 \(the kit's limit of 64\)$/);
  assert.match(ds[0].tip, /a value may not hold itself/);
});

test("a JavaScript value that holds itself is one B004 where it comes round, never a stack overflow, however it branches", { timeout: 5000 }, () => {
  const once = { width: 1, inside: [] };
  once.inside.push(once);
  const a = sheet()("s").body(once).check();
  assert.deepEqual(codes(a), ["B004"]);
  assert.match(a[0].message, /argument 1, key 'inside', item 1: this value is the one at argument 1: it holds itself, so it has no end$/);
  assert.match(a[0].tip, /a value may not hold itself/);

  const twice = { width: 1, inside: [] };
  twice.inside.push(twice, { width: 2 }, twice);
  assert.deepEqual(codes(sheet()("s").body(twice).check()), ["B004"], "one diagnostic, however many ways it comes round");
  assert.throws(() => sheet()("s").body(twice).build(), (e) => !(e instanceof RangeError) && /B004/.test(String(e.message)));

  const loop = { down: [] };
  loop.down.push({ across: [loop] });
  const c = widgets(screen()).layout(loop).check();
  assert.deepEqual(codes(c), ["B004"]);
  assert.match(c[0].message, /key 'down', item 1, key 'across', item 1: this value is the one at argument 1: it holds itself/);
});

test("a deep value under a oneOf whose branches all hold the shape is matched once per place, not once per branch", () => {
  const g = defineGrammar(plain(), withShapes({ node: oneOf({ kind: enumOf(["a"]), "kids?": listOf("node") }, { kind: enumOf(["b"]), "kids?": listOf("node") }) }));
  /** @type {any} */
  let tree = { kind: "b" };
  for (let i = 0; i < 21; i++) tree = { kind: i % 2 ? "a" : "b", kids: [tree] };
  const started = Date.now();
  assert.deepEqual(codes(g("d").body(tree).check()), []);
  assert.ok(Date.now() - started < 1000, `matching took ${Date.now() - started} ms`);
});

test("depth is an option of a shapes entry only, a whole number from 1 to 64, on a shape that holds itself (D011)", () => {
  assert.deepEqual(refused(withShapes({ node: data({ "kids?": listOf("node") }, { depth: 64 }) })), []);
  for (const depth of [0, 1.5, "3", 65]) {
    const ds = refused(withShapes({ node: data({ "kids?": listOf("node") }, { depth }) }));
    assert.deepEqual(codes(ds), ["D011"], String(depth));
    assert.match(ds[0].message, /shape 'node': depth must be a whole number from 1 to 64/);
  }
  const slot = refused(withShapes({ node: { "kids?": listOf("node") } }, data("node", { depth: 3 })));
  assert.deepEqual(codes(slot), ["D011"]);
  assert.match(slot[0].message, /depth is set where the shape is declared/);
  const inner = refused(withShapes({ node: { "kids?": listOf(data("node", { depth: 3 })) } }));
  assert.deepEqual(codes(inner), ["D011"]);
  assert.match(inner[0].message, /depth is set where the shape is declared/);
  const flat = refused(withShapes({ node: data({ n: "number" }, { depth: 3 }) }));
  assert.deepEqual(codes(flat), ["D011"]);
  assert.match(flat[0].message, /shape 'node' does not hold itself, so depth means nothing on it/);
});

// ---- listOf(shape, { min }) ----

test("listOf(shape, { min }) needs that many items: fewer is B004 saying how many, and a plain listOf still takes none", () => {
  const g = defineGrammar(plain(), { root: "doc", shapes: { node: { "kids?": listOf("node", { min: 2 }) } }, constructs: { doc: { opens: [name()], slots: {
    tags: { kind: "decl", args: [data(listOf("string", { min: 1 }))], once: true },
    tree: { kind: "decl", args: [data("node")], once: true },
    loose: { kind: "decl", args: [data(listOf("string"))], once: true },
  } } } });
  assert.deepEqual(codes(g("d").tags(["a"]).tree({ kids: [{}, { kids: [{}, {}] }] }).loose([]).check()), []);
  const none = g("d").tags([]).check();
  assert.deepEqual(codes(none), ["B004"]);
  assert.match(none[0].message, /argument 1: this list takes at least 1 item, got 0/);
  assert.match(none[0].tip, /at least 1 item/);
  const deep = g("d").tree({ kids: [{}, { kids: [{}] }] }).check();
  assert.deepEqual(codes(deep), ["B004"]);
  assert.match(deep[0].message, /argument 1, key 'kids', item 2, key 'kids': this list takes at least 2 items, got 1/);
});

test("listOf's min must be a positive whole number, min is its only option, and it takes one shape (D011)", () => {
  const bad = (/** @type {unknown} */ shape) => refused(withShapes({ node: { "kids?": listOf("node") } }, data(shape)));
  for (const min of [0, 1.5, "1"]) {
    const ds = bad(listOf("string", { min }));
    assert.deepEqual(codes(ds), ["D011"], String(min));
    assert.match(ds[0].message, /listOf\(\)'s min must be a whole number of at least 1/);
  }
  assert.match(bad(listOf("string", { max: 3 }))[0].message, /listOf\(\)'s last argument may only be \{ min \}/);
  assert.match(bad(listOf("string", "number"))[0].message, /listOf\(\) takes one shape/);
  assert.deepEqual(bad(listOf({ min: "number" })), [], "a lone object is the shape, as with data()");
  assert.deepEqual(bad(listOf({ n: "number" }, { min: 1 })), []);
});

// ---- the site and the override of a place in a nested value ----

const SCREEN_HERE = import.meta.url;
/** A Program text over the screen Grammar, loaded as a module. @param {string} body */
const programOf = async (body) => (await import(`data:text/javascript;base64,${Buffer.from(`import { home } from "${SCREEN_HERE}";\n${body}`).toString("base64")}`)).default;
export const home = screen();

const TEXT = `export default ($) => home("home")
  .widget("clock", { title: "Clock" }).widget("mail", { title: "Mail" }).widget("feed", { title: "Feed" })
  .layout({ down: [
    { across: ["clock", { down: ["mail", { across: ["feed", "clock"], gap: 4 }], gap: 6 }], gap: 12 },
    "clock",
  ] });
`;
const BAND_GAP = "arg.home.layout:0.down[0].across[1].down[1].gap";
const STACK_GAP = "arg.home.layout:0.down[0].across[1].gap";

test("siteOf gives a leaf's bounds through a oneOf and a shape name, following the branch the value took", async () => {
  const r = run(await programOf(TEXT));
  assert.deepEqual(r.diagnostics, []);
  const band = siteOf(r.record, BAND_GAP);
  assert.deepEqual([band.value, band.min, band.max, band.above, band.below], [4, 0, 50, undefined, undefined]);
  assert.equal(band.loc.start.line, 4);
  const stack = siteOf(r.record, STACK_GAP);
  assert.deepEqual([stack.value, stack.min, stack.max, stack.above, stack.below], [6, undefined, undefined, 0, 20]);
});

test("an override four levels down goes in, and one out of the leaf's bounds is refused as the text would be, in one bounded message", async () => {
  const fn = await programOf(TEXT);
  assert.equal(run(fn, { args: { [BAND_GAP.slice(4)]: 9 } }).record.layout.down[0].across[1].down[1].gap, 9);
  const ds = run(fn, { args: { [BAND_GAP.slice(4)]: 900 } }).diagnostics;
  assert.deepEqual(codes(ds), ["B004"]);
  assert.equal(ds[0].message, "screen 'home', .layout (the override of home.layout:0.down[0].across[1].down[1].gap): argument 1, key 'down', item 1, key 'across', item 2, key 'down', item 2, key 'gap': 900 is above its max, 50");
});

test("a list of named values at the end of a path stops: no bounds, and no endless walk", async () => {
  const g = defineGrammar(plain(), withShapes({ node: listOf("node") }));
  const r = g("d").body([[], [[]]]).build();
  assert.deepEqual(r.body, [[], [[]]]);
  const s = siteOf(r, "arg.d.body:0[1]");
  assert.deepEqual([s.value, s.min, s.max], [[[]], undefined, undefined]);
});
