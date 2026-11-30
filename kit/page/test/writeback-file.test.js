// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// Write-back writes a call made in the text's own file and no other (issue EtATgS): a line and column of another
// module, looked up in the text, can name an unrelated call. The host says which module URLs the text is.
import { test } from "node:test";
import assert from "node:assert/strict";
import { writeBack, writeBackAll, targetProblem, runAction, createHistory } from "../index.js";
import { run, siteOf } from "../../define/index.js";
import { HERE } from "../fixtures/synth-program.js";
import { dataUrl, textFile } from "./text-file.js";

// the library's .op("a") call is at the same line and column as the text's .op("c") call
const LIB = `import { g } from "${HERE}";

export const voice = () => g("lib")
  .op("a", { ratio: 2, level: 0.5 });
export const declared = (s) => s.param("far", { value: 1, min: 0, max: 2 });
`;
const MAIN = `import { voice, declared } from "${dataUrl(LIB)}";
export default ($) => declared(voice()
  .param("near", { value: 1, min: 0, max: 2 })
  .op("c", { ratio: $.near, level: 1 })
  .op("b", { ratio: 2, level: 0.5 }));
`;
const OWN = `import { g } from "${HERE}";
export default () => g("own")
  .op("a", { ratio: 2, level: 0.5 });
`;
const recordOf = async (text) => {
  const r = run((await import(dataUrl(text))).default);
  assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
  return r.record;
};
const lib = { name: "program.js", urls: new Set([dataUrl(MAIN)]), nameOf: (url) => (url === dataUrl(LIB) ? "package synth's parts.js" : undefined) };

test("a call made in another file is refused H011, naming that file, and nothing is written", async () => {
  const record = await recordOf(MAIN);
  const site = siteOf(record, "arg.lib.op#0:1.ratio");
  assert.equal(site.file, dataUrl(LIB));
  assert.match(MAIN.split("\n")[site.loc.start.line - 1].slice(site.loc.start.column), /^op\("/, "the other file's place holds a call of the text too");
  for (const target of ["arg.lib.op#0:1.ratio", "param.far"]) {
    const w = writeBack(MAIN, record, target, 1.5, lib);
    assert.deepEqual([w.ok, w.code, "text" in w], [false, "H011", false], target);
    assert.match(w.message, /package synth's parts\.js/);
    assert.match(w.message, /program\.js/);
    assert.match(w.fix, /package synth's parts\.js/);
    assert.match(w.fix, /program\.js/);
    assert.deepEqual(targetProblem(MAIN, record, target, lib), { code: w.code, message: w.message, fix: w.fix });
  }
  // a file the host cannot name is named by its URL
  const unnamed = writeBack(MAIN, record, "arg.lib.op#0:1.ratio", 1.5, textFile(MAIN));
  assert.equal(unnamed.code, "H011");
  assert.ok(unnamed.message.includes(dataUrl(LIB)));
});

test("a call made in the text's own file is written as before, beside one that is not", async () => {
  const record = await recordOf(MAIN);
  const w = writeBack(MAIN, record, "arg.lib.op#2:1.level", 0.25, lib);
  assert.equal(w.text, MAIN.replace('.op("b", { ratio: 2, level: 0.5 })', '.op("b", { ratio: 2, level: 0.25 })'));
  // a `$.<name>` argument still retargets to a param the text declares
  const p = writeBack(MAIN, record, "arg.lib.op#1:1.ratio", 2, lib);
  assert.deepEqual([p.retarget, p.text], ["param.near", MAIN.replace('"near", { value: 1', '"near", { value: 2')]);
});

test("one edit of another file's call refuses the whole step, an action's included", async () => {
  const record = await recordOf(MAIN);
  const edits = [{ to: "arg.lib.op#2:1.level", value: 0.25 }, { to: "arg.lib.op#0:1.ratio", value: 3 }];
  assert.equal(writeBackAll(MAIN, record, edits, lib).code, "H011");
  const history = createHistory(MAIN);
  const r = await runAction(async () => edits, { record, state: {}, params: {}, gives: "edits", history, textFile: lib });
  assert.deepEqual([r.ok, r.code, history.text, history.canUndo], [false, "H011", MAIN, false]);
});

test("without the text's file nothing is written: it is the host's mistake", async () => {
  const record = await recordOf(OWN);
  const to = "arg.own.op#0:1.ratio";
  for (const missing of [undefined, null, {}, { name: "x.js" }]) {
    assert.throws(() => writeBack(OWN, record, to, 3, missing), TypeError);
    assert.throws(() => writeBackAll(OWN, record, [{ to, value: 3 }], missing), TypeError);
    assert.throws(() => targetProblem(OWN, record, to, missing), TypeError);
  }
  await assert.rejects(runAction(async () => [{ to, value: 3 }], { record, state: {}, params: {}, gives: "edits", history: createHistory(OWN) }), TypeError);
  assert.equal(writeBack(OWN, record, to, 3, textFile(OWN)).ok, true);
  assert.equal(writeBack(OWN, record, to, 3, textFile(MAIN)).code, "H011", "another text's URLs are not this one's");
});
