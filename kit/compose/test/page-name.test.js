// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// "page" is the built-in page's name (leaf INaY4P): no Dialect or package may take it, so a part of a Dialect named
// page is always the built-in one. A PART a person names page, of any other Dialect, is theirs, and its wires are
// never read as the page's. The serve-beyond case is a document-layout package, which would naturally be "page".
import { test } from "node:test";
import assert from "node:assert/strict";
import { compose, page, PAGE } from "../index.js";
import { defineDialect, defineUI, DefinitionError, list } from "../../define/index.js";
import { checkManifest } from "../../package/index.js";
import { tiny } from "../../run/test/helpers.js";

const NUMBER = "Event<{ value: f64 }>";

test("a Dialect named page is refused, and the tip says whose name it is", () => {
  assert.throws(() => defineDialect({ name: "page" }), (e) => {
    assert.ok(e instanceof DefinitionError);
    assert.deepEqual(e.diagnostics.map((d) => [d.code, d.path]), [["D007", ["name"]]]);
    assert.match(e.diagnostics[0].tip, /built-in page/);
    return true;
  });
  assert.doesNotThrow(() => defineDialect({ name: "pages" }));
});

test("a package named page is refused by its manifest, and the fix says why", () => {
  const manifest = (name) => JSON.stringify({ name, version: "0.1.0", kit: "0.5", entry: { dialect: "a.js", grammar: "b.js" }, files: { "a.js": `sha256-${"A".repeat(43)}=`, "b.js": `sha256-${"A".repeat(43)}=` } });
  const refused = checkManifest(manifest("page"));
  assert.deepEqual(refused.diagnostics.map((d) => d.code), ["K002"]);
  assert.match(refused.diagnostics[0].fix, /built-in page/);
  assert.equal(refused.manifest, null);
  assert.deepEqual(checkManifest(manifest("pages")).diagnostics, []);
});

/** A synth with a `depth` knob and a view, and a source Dialect with an Event output of the same name. */
function packages() {
  const synth = tiny("synth", { state: { got: list("f64", 8) }, inputs: false, ports: { in: { depth: { seam: NUMBER } } } }, { clock: () => ({ tick: 1 / 30 }), init: () => ({ got: [] }), events: { in: { depth: 8 } }, step: (s) => s });
  const ui = defineUI(synth.grammar, { views: { face: { element: "synth-face", module: "./face.js" } }, controls: { depth: { kind: "number", min: 0, max: 10, value: 0 } } });
  const source = tiny("source", { state: { n: "f64" }, inputs: false, ports: { out: { depth: { seam: NUMBER, note: "a depth" } } } }, { clock: () => ({ tick: 1 / 30 }), init: () => ({ n: 0 }), events: { out: { depth: 8 } }, step: (s) => s });
  return { synth, source, options: { packages: [{ name: "synth", ui }], runtimes: [synth.runtime, source.runtime] } };
}

test("the built-in page is still a part of its Dialect, and its wire makes a view's Control playable", () => {
  const { synth, options } = packages();
  const a = synth.grammar("a");
  const built = compose("x").part(a).wire(page.out.depth, a.in.depth).build(options);
  assert.deepEqual(built.parts.filter((p) => p.dialect === PAGE).map((p) => p.name), [PAGE]);
  assert.equal(built.viewControls["a.view.face"].depth, "depth");
});

test("a wire from a part a person named page does not make a view's Control playable", () => {
  const { synth, source, options } = packages();
  const a = synth.grammar("a"), mine = source.grammar("page");
  const built = compose("x").part(mine).part(a).wire(mine.out.depth, a.in.depth).build(options);
  assert.deepEqual(built.wires.map((w) => w.from), ["page.out.depth"]);
  assert.equal(built.viewControls["a.view.face"].depth, null);
});
