// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// Open findings of the review of 46a0842 and dd88f56, skipped until fixed.
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset, loadWorkbench } from "../load.js";
import { createSession } from "../session.js";
import { textFileOf } from "../text-file.js";
import { writeBack } from "../../writeback.js";
import { hashText } from "../../../package/index.js";
import { env, errors } from "./examples-fixture.js";
import { routerWorkbench, ROUTER_GLUE } from "./holders-fixture.js";

const recordOf = (w, part) => w.composed.parts.find((p) => p.name === part).record;
const edit = (text, from, to) => {
  assert.ok(text.includes(from), `${from} is in the text`);
  return text.replace(from, to);
};

test("a call on line 1 of a text with a top-level function is written", { skip: "MUg1QY: kit/define's withScope puts its capture of the functions before line 1's code, which moves that line's columns" }, async () => {
  let glue = edit(ROUTER_GLUE, 'import { bell } from "bell";\n', "");
  glue = edit(glue, 'import { compose } from "kit/compose";', 'import { bell } from "bell"; const makeLow = () => bell("low").size(3);\nimport { compose } from "kit/compose";');
  glue = `${edit(glue, 'const low = bell("low")\n    .size(3);', "const low = makeLow();")}\nfunction unused() { return 1; }\n`;
  const w = await loadWorkbench({ packages: await routerWorkbench(), glue: { path: "workbench.js", text: glue } }, env);
  assert.deepEqual(errors(w), []);
  const r = writeBack(w.source, recordOf(w, "low"), "arg.low.size:0", 7, textFileOf(w));
  assert.equal(r.text, glue.replace(".size(3)", ".size(7)"), r.message);
});

/** A document-layout package a person calls "page", which is also its Dialect's name: its UI declares one Control. */
async function pagePackage() {
  const files = {
    "page.dialect.js": `import { defineDialect, exact } from "kit/define";
export const pageDialect = defineDialect({ name: "page", numberType: "f64", spaces: {}, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, frames: {},
  state: { n: "f64" }, text: (s) => "page " + s.n, ports: { in: { turn: { seam: "Event<{ value: bool }>", note: "turn" } }, out: {} } });
`,
    "page.grammar.js": `import { defineGrammar, name } from "kit/define";
import { pageDialect } from "./page.dialect.js";
export const sheet = defineGrammar(pageDialect, { root: "sheet", constructs: { sheet: { opens: [name()], slots: {} } } });
`,
    "page.runtime.js": `import { defineRuntime } from "kit/define";
import { sheet } from "./page.grammar.js";
export const pageRuntime = defineRuntime(sheet, { clock: () => ({ demand: true }), init: () => ({ n: 0 }), step: (s) => s, events: { in: { turn: 4 } } });
`,
    "page.ui.js": `import { defineUI } from "kit/define";
import { sheet } from "./page.grammar.js";
export const pageUI = defineUI(sheet, { controls: { turn: { kind: "toggle", label: "Turn", value: false } } });
`,
    "examples/one.js": `import { sheet } from "../page.grammar.js";
export default () => sheet("home");
`,
  };
  const hashes = {};
  for (const [p, t] of Object.entries(files)) hashes[p] = await hashText(t);
  files["wb-package.json"] = JSON.stringify({ name: "page", version: "0.1.0", kit: "0.5", description: "A page layout.", entry: { dialect: "page.dialect.js", grammar: "page.grammar.js", runtime: "page.runtime.js", ui: "page.ui.js" }, examples: ["examples/one.js"], files: hashes });
  return files;
}

// either fix passes: the name is refused when the package loads, or the package is treated as any other
test("a package named page keeps its Controls", { skip: "INaY4P: kit/compose's analyze leaves out the UI of every part whose Dialect is named page" }, async () => {
  const w = await loadPreset({ packages: { page: await pagePackage() }, package: "page", example: "examples/one.js" }, env);
  if (w.diagnostics.some((d) => d.code.startsWith("K"))) return;
  assert.deepEqual(errors(w), []);
});

test("and its part named page is listed, not taken for the built-in page", { skip: "INaY4P: isPagePart takes a part named page of a Dialect named page for the built-in one, which is neither listed nor stepped" }, async () => {
  const glue = 'import { sheet } from "page";\nimport { compose } from "kit/compose";\nexport default () => compose("x").part(sheet("page"));\n';
  const w = await loadWorkbench({ packages: { page: await pagePackage() }, glue: { path: "workbench.js", text: glue } }, env);
  if (!w.composed || errors(w).length) return;
  assert.deepEqual(createSession(w, { requestFrame: () => {} }).snapshot().parts.map((p) => p.part), ["page"]);
});
