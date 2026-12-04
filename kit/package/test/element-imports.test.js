// @ts-nocheck: the definitions here are minimal and cast loosely.
// A custom element's module may not reach the package's Grammar, UI or runtime module (K022): a page defines an element
// once, so that module and what it imports are carried from one version of a package to the next, and a Grammar kept
// that way would gather every version's UI and runtime. A data workbench's custom table.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, defineUI, defineRuntime, exact, list, KIT_VERSION } from "../../define/index.js";
import { loadPackage, hashText } from "../index.js";

const dialect = defineDialect({
  name: "ledger", numberType: "f64", spaces: { s: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
  slots: { v: { params: [], returns: "f64", space: "s" } }, state: { t: "f64", rows: list("str", 4) }, text: (s) => String(s.t),
});
const grammar = defineGrammar(dialect, { root: "p", constructs: { p: { opens: [], slots: {} } } });
const ui = defineUI(grammar, { views: { sheet: { element: "ledger-sheet", module: "./sheet.js" }, chart: { render: "./chart.js" } } });
const runtime = defineRuntime(grammar, { clock: () => ({ tick: 1 / 8 }), init: () => ({ t: 0, rows: [] }), step: (s) => s });
const MODULES = { "ledger.dialect.js": { d: dialect }, "ledger.grammar.js": { g: grammar }, "ledger.ui.js": { u: ui }, "ledger.runtime.js": { r: runtime } };
const element = (imports) => `${imports}customElements.define("ledger-sheet", class extends HTMLElement {});\n`;
const SRC = {
  "ledger.dialect.js": `import { defineDialect } from "kit/define";\n`,
  "ledger.grammar.js": `import { defineGrammar } from "kit/define";\nimport "./ledger.dialect.js";\n`,
  "ledger.ui.js": `import { defineUI } from "kit/define";\nimport "./ledger.grammar.js";\n`,
  "ledger.runtime.js": `import "./ledger.grammar.js";\n`,
  "sheet.js": element(""),
  "chart.js": `export const render = () => "";\n`,
};

async function load(over = {}, more = {}) {
  const src = { ...SRC, ...over };
  const hashes = {};
  for (const [p, t] of Object.entries(src)) hashes[p] = await hashText(t);
  const manifest = { name: "ledger", version: "0.1.0", kit: KIT_VERSION, entry: { dialect: "ledger.dialect.js", grammar: "ledger.grammar.js", ui: "ledger.ui.js" }, modules: ["chart.js", "sheet.js"], files: hashes, ...more };
  return loadPackage({ ...src, "wb-package.json": JSON.stringify(manifest) }, { importModule: async (p) => MODULES[p], kitVersion: KIT_VERSION });
}
const runtimeEntry = { entry: { dialect: "ledger.dialect.js", grammar: "ledger.grammar.js", ui: "ledger.ui.js", runtime: "ledger.runtime.js" } };

for (const [entry, more] of [["ledger.grammar.js", {}], ["ledger.ui.js", {}], ["ledger.runtime.js", runtimeEntry]]) {
  test(`K022: an element's module that imports ${entry} is refused, naming both and how to restructure`, async () => {
    const files = { "sheet.js": element(`import "./${entry}";\n`) };
    const r = await load(files, more);
    assert.deepEqual(r.diagnostics.map((d) => d.code), ["K022"]);
    const [d] = r.diagnostics;
    assert.equal(d.file, "sheet.js");
    assert.equal(d.line, 1);
    assert.ok(d.message.includes("sheet.js") && d.message.includes(entry), d.message);
    assert.match(d.fix, /snapshot/);
    assert.match(d.fix, /module of its own/);
    assert.equal(r.grammar, null);
  });
}

test("K022: reached through a module the element imports, and by a re-export, the chain is named", async () => {
  const r = await load({ "sheet.js": element(`import "./cells.js";\n`), "cells.js": `export * from "./format.js";\n`, "format.js": `import "./ledger.ui.js";\nexport const x = 1;\n` });
  assert.deepEqual(r.diagnostics.map((d) => d.code), ["K022"]);
  assert.match(r.diagnostics[0].message, /sheet\.js imports cells\.js imports format\.js imports ledger\.ui\.js/);
});

test("an element may import the Dialect, and a module of its own that the Grammar imports too", async () => {
  const r = await load({
    "sheet.js": element(`import "./ledger.dialect.js";\nimport "./format.js";\n`), "format.js": `export const x = 1;\n`,
    "ledger.grammar.js": `import { defineGrammar } from "kit/define";\nimport "./ledger.dialect.js";\nimport "./format.js";\n`,
  });
  assert.deepEqual(r.diagnostics, []);
});

test("a render view's file and an action's module are new with each version, and may import what they like", async () => {
  const r = await load({ "chart.js": `import "./ledger.grammar.js";\nexport const render = () => "";\n` });
  assert.deepEqual(r.diagnostics, []);
});
