// @ts-nocheck: the declarations are wrong on purpose, which TypeScript cannot follow here.
// A UI shows its own element as a view, and defineUI refuses the `stage` key that was the older way (leaf RpiwS4).
// The refusal's tip writes the same element as a view, so each test that reads the tip also builds a UI with what
// it says. The package is an FM synth with a face of its own, which is no founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, defineUI, exact, name, DefinitionError } from "../index.js";

const dialect = defineDialect({
  name: "fm", numberType: "f64", spaces: { s: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
  slots: { v: { params: [], returns: "f64", space: "s" } }, state: { level: "f64" }, text: (s) => String(s.level),
});
const fm = defineGrammar(dialect, { root: "p", constructs: { p: { opens: [name()], slots: {} } } });
const moduleText = () => 'customElements.define("fm-face", class extends HTMLElement {});';

function refused(decl) {
  try { defineUI(fm, decl, { moduleText }); return []; } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    return e.diagnostics;
  }
}
/** The `views: { … }` a tip writes, its view named `face` and any other placeholder left as it is. */
function viewsOf(tip) {
  const from = tip.indexOf("views: {");
  assert.ok(from >= 0, `the tip writes views: { … }: ${tip}`);
  let depth = 0;
  for (let i = tip.indexOf("{", from); i < tip.length; i++) {
    if (tip[i] === "{") depth++;
    else if (tip[i] === "}" && --depth === 0) return tip.slice(from, i + 1).replace("<view>", "face");
  }
  throw new Error(`unbalanced: ${tip}`);
}
const declarationOf = (text) => new Function(`return ({ ${text} });`)();

test("stage is refused with one U001 whose tip writes the same element as a view, and a UI with that view builds", () => {
  const [d, ...rest] = refused({ stage: { element: "fm-face", module: "./face.js" } });
  assert.deepEqual(rest, []);
  assert.equal(d.code, "U001");
  assert.deepEqual(d.path, ["stage"]);
  assert.match(d.message, /no key 'stage'/);
  assert.match(d.message, /view/);
  const decl = declarationOf(viewsOf(d.tip));
  assert.deepEqual(decl, { views: { face: { element: "fm-face", module: "./face.js" } } });
  const ui = defineUI(fm, decl, { moduleText });
  assert.deepEqual(ui.views.face, { element: "fm-face", module: "./face.js" });
  assert.ok(!("stage" in ui));
});

test("the tip says what changes for the element: one snapshot property, and wb-control reaching its own part's Controls", () => {
  const [d] = refused({ stage: { element: "fm-face", module: "./face.js" } });
  assert.match(d.tip, /one `snapshot` property/);
  assert.match(d.tip, /snapshot\.state/);
  assert.match(d.tip, /snapshot\.params/);
  assert.match(d.tip, /no text/);
  assert.match(d.tip, /wb-control reaches only its own part's Controls/);
});

test("a stage that gives no element or module to echo gets placeholders, and is still one U001", () => {
  for (const stage of [{}, undefined, null, "fm-face", 5n, { element: 7, module: ["./face.js"] }]) {
    const ds = refused({ stage });
    assert.deepEqual(ds.map((d) => [d.code, d.path.join(".")]), [["U001", "stage"]], String(stage));
    assert.match(ds[0].tip, /element: "<package>-<tag>", module: "\.\/<file>\.js"/);
  }
});

test("what a stage holds is not judged, and what is beside it still is", () => {
  const ds = refused({ stage: { element: "Nope", module: "../x.js", emits: ["a"], zoom: 2, pointer: "hit" }, views: { face: { element: "Nope", module: "./face.js" } } });
  assert.deepEqual(ds.map((d) => [d.code, d.path.join(".")]), [["U001", "stage"], ["U008", "views.face.element"]]);
  // the echoed values are the author's own, so a wrong tag is U008 once it is a view
  assert.match(ds[0].tip, /element: "Nope", module: "\.\.\/x\.js"/);
});

test("a stage that named one of the Dialect's outputs is sent to a render file, since it had no element", () => {
  const ds = refused({ stage: { draw: "screen" } });
  assert.deepEqual(ds.map((d) => [d.code, d.path.join(".")]), [["U001", "stage"]]);
  assert.match(ds[0].tip, /views: \{ <view>: \{ render: "\.\/<file>\.js" \} \}/);
});

test("a misspelled views is still offered as views, and stage is never offered as a key", () => {
  const [d] = refused({ veiws: {} });
  assert.match(d.message, /Did you mean 'views'\?/);
  const [other] = refused({ stag: {} });
  assert.doesNotMatch(`${other.message} ${other.tip}`, /'stage'|\bstage,/);
});

test("a view named stage, and a UI with a view and no stage, still build", () => {
  const ui = defineUI(fm, { views: { stage: { element: "fm-face", module: "./face.js" } } }, { moduleText });
  assert.deepEqual(Object.keys(ui.views), ["stage"]);
  assert.ok(!("stage" in ui));
});
