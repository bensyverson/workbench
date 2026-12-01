// @ts-nocheck: the helpers under test are plain arrows whose text is compiled, never called, so they are untyped on purpose.
// Leaf EyzfAf: a diagnostic about a top-level helper is reported at the helper's own line of the file, not at the line of
// the lambda that reaches it or of the Program's opening. A host that has the file's text passes each helper's place in
// `BuildOptions.places` (`moduleScope` builds it); `lambda.loc` stays the place inside the helper's own text.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, exact, name, data, lambda, withScope, moduleScope } from "../index.js";
import { router } from "../fixtures/holders.js";

/** A picture language: one frame, a lambda that can fail to lower. */
const picture = () => defineGrammar(defineDialect(/** @type {any} */ ({
  name: "picture", numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
  slots: { shade: { params: ["f64"], returns: "f64", space: "plain" } }, state: { t: "f64" }, text: () => "",
  frames: { cell: { dims: 2, note: "one cell", extent: (/** @type {any} */ r) => ({ min: [0, 0], max: [r.size, r.size] }) } },
})), {
  root: "picture",
  constructs: { picture: { opens: [name()], slots: {
    size: { kind: "decl", args: [data("number")], once: true, required: true },
    shade: { kind: "decl", args: [lambda("shade")] },
  } } },
});

/** @param {string} src */
const load = (src) => import(`data:text/javascript,${encodeURIComponent(src)}`);

/** The file: the helper's declaration is far below the line the lambda is on. */
const FILE = [
  "// a workbench file",
  "const lambdaLine = 2;",
  "", "", "", "", "", "", "", "",
  "const off = (x) =>",
  "  x + 1 +",
  "  x.nothing;",
  "",
  "function offToo(x) {",
  "  return x.nothing;",
  "}",
  "",
].join("\n");

/** The options a host builds from FILE, with the helpers' real functions. */
const optionsFor = async () => moduleScope(FILE, await load(withScope(FILE)));

test("moduleScope carries each helper's own place: its line (1-based) and column, with the text that vouches", async () => {
  const o = await optionsFor();
  assert.deepEqual(o.places.off, { src: "(x) =>\n  x + 1 +\n  x.nothing", line: 11, column: 12 });
  assert.equal(o.places.off.src, o.sources.off);
  assert.deepEqual(o.places.offToo, { src: o.sources.offToo, line: 15, column: 0 });
  assert.ok("lambdaLine" in o.places, "a constant has a place too");
});

test("a helper a held Program's lowering refuses is reported at the helper's line in the file, not the opening's", async () => {
  const o = await optionsFor();
  const mix = router();
  const art = picture()("art").size(4);
  art.shade("(x) => off(x)");
  const ds = mix("mix").instrument(art).check({ ...o, scope: { off: o.scope.off ?? ((x) => x) }, sources: { off: o.sources.off } });
  assert.deepEqual(ds.map((d) => d.code), ["L002"], JSON.stringify(ds));
  // `x.nothing` is on the third line of the helper's text, which starts on line 11
  assert.equal(ds[0].loc.start.line, 13);
  assert.equal(ds[0].lambda.loc.start.line, 3, "the place inside the helper's text is kept");
  assert.match(ds[0].lambda.src, /x\.nothing/);
});

test("the column of a first-line diagnostic is shifted by the helper's own column", async () => {
  const text = "\n\nconst off = (x) => x.nothing;\n";
  const o = moduleScope(text, await load(withScope(text)));
  const ds = router()("mix").instrument(picture()("art").size(4).shade("(x) => off(x)")).check({ ...o });
  assert.deepEqual(ds.map((d) => d.code), ["L002"], JSON.stringify(ds));
  assert.equal(ds[0].loc.start.line, 3);
  assert.equal(ds[0].loc.start.column, 12 + ds[0].lambda.loc.start.column);
});

test("a build diagnostic about a helper (B008) is at the helper's line too, whichever lambda reaches it", async () => {
  const text = "\n\n\n\n\nconst off = (x) =>\n  zzz + x;\n";
  const o = moduleScope(text, await load(withScope(text)));
  const b = picture()("art").size(4).shade("(x) => off(x)");
  const ds = b.check({ scope: o.scope, sources: o.sources, places: o.places });
  const b008 = ds.find((d) => d.code === "B008");
  assert.ok(b008, JSON.stringify(ds));
  assert.equal(b008.loc.start.line, 7, "`zzz` is on the second line of the helper, which starts on line 6");
  assert.equal(b008.lambda.loc.start.line, 2);
});

test("without a place for the helper, the diagnostic stays where it was (the Program's opening)", () => {
  const off = (x) => x.nothing;
  const b = picture()("art").size(4).shade("(x) => off(x)");
  const ds = router()("mix").instrument(b).check({ scope: { off }, sources: { off: String(off) } });
  assert.deepEqual(ds.map((d) => d.code), ["L002"]);
  assert.match(ds[0].file, /helper-lines\.test\.js$/);
});

test("a place whose text is not the unit's is not used: a unit declared with .fn that shares a helper's name", async () => {
  const text = "\n\n\n\nconst off = (x) => x.nothing;\n";
  const o = moduleScope(text, await load(withScope(text)));
  const ds = router()("mix").instrument(picture()("art").size(4).shade("(x) => off(x)")).check({ scope: o.scope, sources: o.sources, places: { off: { ...o.places.off, src: "(y) => y.other" } } });
  assert.deepEqual(ds.map((d) => d.code), ["L002"]);
  assert.match(ds[0].file, /helper-lines\.test\.js$/);
  assert.notEqual(ds[0].loc.start.line, 5, "the place named another text, so it is not this unit's");
});

test("a function declaration is placed too: its line, and on its first line the column shifted past `function name`", async () => {
  const text = "\n\nfunction off(x) { return x.nothing; }\nfunction two(x) {\n  return x.nothing;\n}\n";
  const o = moduleScope(text, await load(withScope(text)));
  /** @param {string} helper */
  const found = (helper) => router()("mix").instrument(picture()("art").size(4).shade(`(x) => ${helper}(x)`)).check({ ...o })[0];
  const one = found("off");
  assert.equal(one.code, "L002");
  assert.equal(one.loc.start.line, 3);
  assert.equal(text.split("\n")[2].slice(one.loc.start.column, one.loc.start.column + 7), "nothing", "the column is in the file's own line");
  const next = found("two");
  assert.equal(next.loc.start.line, 5);
  assert.equal(next.loc.start.column, "  return x.".length);
});
