// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// Findings of the review of 0cd8f79 (write-back and the file a call was made in), held as regression tests.
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset, loadWorkbench, reloadText } from "../load.js";
import { textFileOf, listedFile } from "../text-file.js";
import { writeBack } from "../../writeback.js";
import { env, errors } from "./examples-fixture.js";
import { compose } from "../../../compose/index.js";
import { routerPackage, routerWorkbench, ROUTER_GLUE } from "./holders-fixture.js";

const recordOf = (w, part) => w.composed.parts.find((p) => p.name === part).record;
const edit = (text, from, to) => {
  assert.ok(text.includes(from), `${from} is in the text`);
  return text.replace(from, to);
};

/** The router's composing file loaded with its `low` bell made by a helper, and `also` added after `.instrument(low)`. */
async function helperGlue(also, before = "") {
  let glue = edit(ROUTER_GLUE, `const low = bell("low")
    .size(3);`, `const mk = (n) => bell(n)
    .size(3);
  const low = mk("low");${before}`);
  glue = edit(glue, ".instrument(low).instrument(high)", `.instrument(low)${also}.instrument(high)`);
  const w = await loadWorkbench({ packages: await routerWorkbench(), glue: { path: "workbench.js", text: glue } }, env);
  assert.deepEqual(errors(w), []);
  return { w, glue, write: () => writeBack(w.source, recordOf(w, "low"), "arg.low.size:0", 7, textFileOf(w)) };
}

test("a composing file's helper that makes a part and a held Program is not written: its literal is two Programs'", async () => {
  const { w, write } = await helperGlue(`.instrument(mk("other"))`);
  assert.equal(write().code, "H011");
  // the other bell's own line is one call, and still written
  const high = writeBack(w.source, recordOf(w, "high"), "arg.high.size:0", 6, textFileOf(w));
  assert.equal(high.text, w.source.replace(".size(4)", ".size(6)"));
});

test("nor one that makes a part and a Program a held Program holds", async () => {
  const { write } = await helperGlue(`.instrument(inner)`, `\n  const inner = router("inner").instrument(mk("other"));`);
  assert.equal(write().code, "H011");
});

test("a helper's Program that is a part and held, by one holder or two, is one call, and written", async () => {
  for (const [also, before] of [["", ""], [".instrument(inner)", `\n  const inner = router("inner").instrument(low);`]]) {
    const { glue, write } = await helperGlue(also, before);
    assert.equal(write().text, glue.replace(".size(3)", ".size(7)"));
  }
});

test("a call on the same line as an import is written: its column is the text's, not the rewritten module's", async () => {
  const example = `import { router } from "../router.grammar.js";
import { drum } from "../drum.grammar.js";
import { bell } from "../bell.grammar.js"; const low = () => bell("low").size(3);

export default () => { const l = low(); return router("desk").instrument(l).route("one", l.in.ring).rate(4); };
`;
  const w = await loadPreset({ packages: { router: await routerPackage(example) }, package: "router", example: "examples/two.js" }, env);
  assert.deepEqual(errors(w), []);
  const r = writeBack(w.source, recordOf(w, "desk"), "arg.low.size:0", 7, textFileOf(w));
  assert.equal(r.text, example.replace(".size(3)", ".size(7)"));
});

test("and in a composing file, on the line of one of its imports, a text built again included", async () => {
  let glue = edit(ROUTER_GLUE, `import { bell } from "bell";
import { drum } from "drum";
`, `import { drum } from "drum";
import { bell } from "bell"; const makeLow = () => bell("low").size(3);
`);
  glue = edit(glue, `const low = bell("low")
    .size(3);`, "const low = makeLow();");
  const w = await loadWorkbench({ packages: await routerWorkbench(), glue: { path: "workbench.js", text: glue } }, env);
  assert.deepEqual(errors(w), []);
  const r = writeBack(w.source, recordOf(w, "low"), "arg.low.size:0", 7, textFileOf(w));
  assert.equal(r.text, glue.replace(".size(3)", ".size(7)"));
  const again = await reloadText(w, r.text, env);
  assert.deepEqual(errors(again), []);
  assert.equal(writeBack(again.source, recordOf(again, "low"), "arg.low.size:0", 8, textFileOf(again)).text, glue.replace(".size(3)", ".size(8)"));
});

// WebKit drops the frame of a concise arrow's last call (`() => compose("a")….show(x)`), so glueSite names the frame
// that called the glue: the host's own load.js (seen in jsc, the frames being callGlue's caller)
test("a composition diagnostic whose file is no module of the workbench is listed on the text", () => {
  const loaded = { packages: [], program: { kind: "glue", path: "workbench.js" }, sourceName: "workbench.js", textUrls: new Set() };
  assert.equal(listedFile(loaded, "http://localhost:8000/kit/page/host/load.js"), "workbench.js");
});

// the same placing, made to happen here: the glue's calls are made by a function of this file, no module of the workbench
test("and with no line, which is that other file's too; a call of the text's keeps its line", async () => {
  const packages = await routerWorkbench();
  const first = await loadWorkbench({ packages, glue: { path: "workbench.js", text: ROUTER_GLUE } }, env);
  const { bell } = await import(/** @type {string} */ (first.packages.find((p) => p.name === "bell").urls.get("bell.grammar.js")));
  const stubbed = { ...env, importUrl: (url) => (url.startsWith("data:") && Buffer.from(url.split(",")[1], "base64").toString().includes("stubbed glue") ? { default: () => compose("band").part(bell("low").size(3)).part(bell("low").size(4)) } : env.importUrl(url)) };
  const w = await loadWorkbench({ packages, glue: { path: "workbench.js", text: 'import { compose } from "kit/compose"; // stubbed glue\nexport default () => compose("band");\n' } }, stubbed);
  const found = w.diagnostics.find((d) => d.code === "S101");
  assert.equal(found.file, "workbench.js");
  assert.equal(found.line, undefined);
  assert.match(found.text, /^workbench\.js: S101 /);

  const own = await loadWorkbench({ packages, glue: { path: "workbench.js", text: edit(ROUTER_GLUE, 'bell("high")', 'bell("low")') } }, env);
  const kept = own.diagnostics.find((d) => d.code === "S101");
  assert.equal(kept.file, "workbench.js");
  assert.match(kept.text, /^workbench\.js:\d+: S101 /);
  assert.equal(typeof kept.line, "number");
});
