// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// What the render check costs a view with wide bound inputs (leaf jol6eF): a 37-option select and a 512-step range
// input, each bound to a param. The check asks the host's judge about every value they can send, on each of the run's
// first frames, and the judge's answer to "can this target be written back?" does not depend on the value: it must not
// parse the Program's text once per value. The counter is write-back's `parseStats`; the rule is in
// kit/page/README.md ("What a judgment costs").
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { setFlagsFromString } from "node:v8";
import { runInNewContext } from "node:vm";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, reloadText } from "../../../core/load.js";
import { renderDiagnostics } from "../view-check.js";
import { createSession } from "../session.js";
import { parseStats } from "../../writeback.js";
import { createElementEvents } from "../element-events.js";
import { plant, RENDER_FIXTURE } from "../fixtures/render-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const dir = (p) => fileURLToPath(new URL(`../../../../${RENDER_FIXTURE.dir}/${p}`, import.meta.url));
const PACKAGES = Object.fromEntries(RENDER_FIXTURE.packages.map((n) => [n, readPackageDir(dir(n))]));
const GLUE = readFileSync(dir(RENDER_FIXTURE.glue), "utf8");

/** The check's diagnostics, and the texts parsed while it ran, for `markup` planted in the pins panel. */
async function checked(markup) {
  const pins = await plant(PACKAGES.pins, "pins-panel.js", (t) => t.replace('<p id="pins-clock"', `${markup}<p id="pins-clock"`));
  const loaded = await loadWorkbench({ packages: { ...PACKAGES, pins }, glue: { path: RENDER_FIXTURE.glue, text: GLUE } }, env);
  const before = parseStats.parses;
  const found = await renderDiagnostics(loaded, env.importUrl);
  return { found: found.map((d) => `${d.code} ${d.message}`), parses: parseStats.parses - before, loaded };
}
/** A select of 37 options bound to the Control `mode`, which takes "soft" and "hard": `extra` more options after them. */
const select = (extra = "") => `<select id="x-s" wb-control="mode">${Array.from({ length: 37 }, (_, i) => (i % 2 ? '<option value="soft">soft</option>' : '<option value="hard">hard</option>')).join("")}${extra}</select>`;
/** A range of 511 values, 0 to 40 by 0.0784: just under the 512 the check judges step by step. */
const range = (name) => `<input id="x-r" type="range" min="0" max="40" step="0.0784" ${name}/>`;

test("a 37-option select and a 511-value range parse the text a bounded number of times", async () => {
  const r = await checked(`${select()}${range('wb-param="tilt"')}`);
  assert.deepEqual(r.found.filter((d) => /^W/.test(d)), []);
  // one text, one parse: not one per value (37 + 511 values, each a preview and a commit, on four frames)
  assert.ok(r.parses <= 2, `parsed ${r.parses} times`);
});

test("the range on a wb-edit of a param parses as many times", async () => {
  const r = await checked(`${select()}${range('wb-edit="param.tilt"')}`);
  assert.deepEqual(r.found.filter((d) => /^W/.test(d)), []);
  assert.ok(r.parses <= 2, `parsed ${r.parses} times`);
});

test("a value the host refuses is still found among the 37 options", async () => {
  const r = await checked(select('<option value="bogus">bogus</option>'));
  assert.ok(r.found.some((d) => /^W009 .*<select wb-control="mode"> can send \{.*"bogus".*which the host refuses: N012/.test(d)), r.found.join("\n"));
});


test("a target's answer is kept while the text and the record stand, and asked again when the text changes", async () => {
  const { loaded } = await checked('<span id="x-n"></span>');
  const session = createSession(loaded, { requestFrame: () => 0 });
  const { page } = session;
  const old = session.recordOf("board");
  const first = page.writeProblem("board", "param.nonsense");
  assert.equal(first?.code, "H011");
  assert.equal(page.writeProblem("board", "param.nonsense"), first, "the same answer, not asked again");
  const written = page.writeProblem("board", "param.tilt");
  assert.equal(written, null, "a param the text declares can be written");
  // the text is the run's to move (2026-12-02): an edit put in force, then the record of the text before put back
  assert.deepEqual(session.install(await reloadText(loaded, `\n\n${loaded.source}`, env)), { ok: true });
  assert.equal(page.writeProblem("board", "param.tilt"), null, "the new text and its record");
  page.logRebuild("board", old);
  assert.equal(page.writeProblem("board", "param.tilt")?.code, "H012", "an edited text is asked again: the record was built from another");
});

/** Element events whose build counts its calls, and whose stamp the test moves. */
function counting(stamp) {
  const seen = { builds: 0, stamp: { text: "t1", params: "{}" }, refuse: new Set() };
  const events = createElementEvents({
    controls: () => [], control: () => [], setParam: () => [], logRebuild: () => {}, commit: () => {}, refused: () => {},
    writeProblem: () => null, declares: () => true, paramProblem: () => null,
    build: (part, to, value) => { seen.builds++; if (seen.refuse.has(value)) throw new Error(`the Program does not take ${value}`); return { part, to, value }; },
    ...(stamp ? { buildStamp: () => [seen.stamp.text, seen.stamp.params] } : {}),
  });
  const judge = (value, phase = "commit") => events.judge("wb-edit", { to: "arg.at", value, phase }, "board");
  return { seen, events, judge };
}

test("an argument's value is built once to be judged, however often the markup sends it", () => {
  const { seen, judge } = counting(true);
  for (let frame = 0; frame < 4; frame++) for (let v = 0; v < 37; v++) judge(v);
  assert.equal(seen.builds, 37, "37 values, four frames, a build each");
  judge(36, "preview");
  assert.equal(seen.builds, 37, "a preview builds nothing, and a commit's answer is not asked again");
});

test("a kept build answer is asked again when what the build reads changes, and a refusal is kept as a refusal", () => {
  const { seen, judge } = counting(true);
  seen.refuse.add(5);
  assert.deepEqual(judge(5).map((d) => d.code), ["H012"]);
  assert.deepEqual(judge(5).map((d) => d.code), ["H012"], "the same refusal");
  assert.equal(seen.builds, 1);
  seen.refuse.delete(5);
  seen.stamp.params = '{"a":1}';
  assert.deepEqual(judge(5), [], "other params: built again, and taken");
  assert.equal(seen.builds, 2);
  seen.stamp.text = "t2";
  judge(5);
  assert.equal(seen.builds, 3, "another text: built again");
});

test("handle builds every time: a build that is logged is never a kept one", () => {
  const { seen, events } = counting(true);
  events.judge("wb-edit", { to: "arg.at", value: 1 }, "board");
  events.handle("wb-edit", { to: "arg.at", value: 1 }, "board");
  assert.equal(seen.builds, 2);
});

test("a judgment keeps its answer and not the record it built: a composition's record is large, and a check sends thousands of values", async () => {
  setFlagsFromString("--expose-gc");
  const gc = runInNewContext("gc");
  const built = [];
  const events = createElementEvents({
    controls: () => [], control: () => [], setParam: () => [], logRebuild: () => {}, commit: () => {}, refused: () => {},
    writeProblem: () => null, declares: () => true, paramProblem: () => null, buildStamp: () => ["t1"],
    build: (part, to, value) => { const record = { part, to, value }; built.push(new WeakRef(record)); return record; },
  });
  for (let v = 0; v < 8; v++) events.judge("wb-edit", { to: "arg.at", value: v }, "board");
  // a WeakRef holds its target until the job that made it ends
  await new Promise((r) => setTimeout(r, 0));
  gc();
  assert.equal(built.length, 8);
  assert.equal(built.filter((r) => r.deref()).length, 0);
  assert.deepEqual(events.judge("wb-edit", { to: "arg.at", value: 3 }, "board"), []);
  assert.equal(built.length, 8, "still not built again");
});

test("a host with no stamp keeps nothing", () => {
  const { seen, judge } = counting(false);
  judge(1);
  judge(1);
  assert.equal(seen.builds, 2);
});
