// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// Open findings of the review of 0cd8f79 (write-back and the file a call was made in), each skipped until fixed.
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset, loadWorkbench } from "../load.js";
import { textFileOf, listedFile } from "../text-file.js";
import { writeBack } from "../../writeback.js";
import { env, errors } from "./examples-fixture.js";
import { routerPackage, routerWorkbench, ROUTER_GLUE } from "./holders-fixture.js";

const recordOf = (w, part) => w.composed.parts.find((p) => p.name === part).record;
const edit = (text, from, to) => {
  assert.ok(text.includes(from), `${from} is in the text`);
  return text.replace(from, to);
};

test("a composing file's helper that makes a part and a held Program is not written: its literal is two Programs'", { skip: "TGsy0r: kit/compose counts a call across the parts' records only, not the Programs they hold" }, async () => {
  let glue = edit(ROUTER_GLUE, `const low = bell("low")
    .size(3);`, `const mk = (n) => bell(n)
    .size(3);
  const low = mk("low");`);
  glue = edit(glue, ".instrument(low)", `.instrument(low).instrument(mk("other"))`);
  const w = await loadWorkbench({ packages: await routerWorkbench(), glue: { path: "workbench.js", text: glue } }, env);
  assert.deepEqual(errors(w), []);
  assert.equal(writeBack(w.source, recordOf(w, "low"), "arg.low.size:0", 7, textFileOf(w)).code, "H011");
});

test("a call on the same line as an import is written: its column is the text's, not the rewritten module's", { skip: "u7LcwD: a site's column is in the module with its specifiers replaced by URLs" }, async () => {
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

// WebKit drops the frame of a concise arrow's last call (`() => compose("a")….show(x)`), so glueSite names the frame
// that called the glue: the host's own load.js (seen in jsc, the frames being callGlue's caller)
test("a composition diagnostic whose file is no module of the workbench is listed on the text", { skip: "JCykxt: under WebKit a glue's last call is placed in the host's load.js, and listed under that URL" }, () => {
  const loaded = { packages: [], program: { kind: "glue", path: "workbench.js" }, sourceName: "workbench.js", textUrls: new Set() };
  assert.equal(listedFile(loaded, "http://localhost:8000/kit/page/host/load.js"), "workbench.js");
});
