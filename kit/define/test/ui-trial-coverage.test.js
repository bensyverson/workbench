// @ts-nocheck: the declarations are wrong on purpose, which TypeScript cannot follow here.
// Behaviors of defineUI that only the UI trial's checker tests exercised, which retired when that harness was frozen
// (leaf RpiwS4). The package is a water tank, which is no founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, defineUI, exact, name, DefinitionError } from "../index.js";

const dialect = defineDialect({
  name: "tank", numberType: "f64", spaces: { s: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
  slots: { v: { params: [], returns: "f64", space: "s" } }, state: { level: "f64" }, text: (s) => String(s.level),
});
const tank = defineGrammar(dialect, { root: "p", constructs: { p: { opens: [name()], slots: {} } } });

function refused(decl, options) {
  try { defineUI(tank, decl, options); return []; } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    return e.diagnostics;
  }
}
const summary = (ds) => ds.map((d) => [d.code, d.path.join(".")]);
/** A UI of one element view, whose module's text is `text`. */
const element = (tag, text) => refused({ views: { face: { element: tag, module: "./face.js" } } }, { moduleText: () => text });

test("U008: a module defines its tag through a top-level const or window.customElements, and a tag may hold _ and .", () => {
  const body = "class F extends HTMLElement {}\n";
  assert.deepEqual(element("tank-face", `const TAG = "tank-face";\n${body}customElements.define(TAG, F);\n`), []);
  assert.deepEqual(element("tank-face", `${body}window.customElements.define("tank-face", F);\n`), []);
  for (const tag of ["tank-my_face", "tank-a.b"]) assert.deepEqual(element(tag, `${body}customElements.define("${tag}", F);\n`), [], tag);
  assert.deepEqual(summary(element("tank-face", `const TAG = "tank-other";\n${body}customElements.define(TAG, F);\n`)), [["U008", "views.face.module"]]);
});

test("U003: an annotate view qualified by a package, its own or another, is refused with the bare name", () => {
  for (const name of ["tank.traces", "pump.traces"]) {
    const [d, ...rest] = refused({ annotate: { [name]: { level: { note: "x" } } } });
    assert.deepEqual([d.code, d.path, rest], ["U003", ["annotate", name], []]);
    assert.match(d.tip, /name your own view: traces/);
  }
});

test("U001: an inputs key is refused with a tip that says to declare controls", () => {
  const [d, ...rest] = refused({ inputs: { object: "Pad" } });
  assert.deepEqual([d.code, d.path, rest], ["U001", ["inputs"], []]);
  assert.match(d.tip, /^write controls: /);
});
