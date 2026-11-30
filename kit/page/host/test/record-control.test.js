// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// The `record` Control kind on a loaded workbench (project/2026-11-30-view-drag-draft.md, "Revised draft"), on
// examples/drag (a reading list on shelves and trucks in a yard, no founding example): a view's click sends the
// input's own record, the input seam judges it (N012), the load check asks the same judge (W009), and the records are
// logged as sent and delivered in order.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench } from "../../../core/load.js";
import { replay } from "../../../run/index.js";
import { createSession } from "../session.js";
import { renderDiagnostics } from "../view-check.js";
import { frames } from "../../fixtures/bench.js";
import { plant } from "../fixtures/render-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const dir = (p) => fileURLToPath(new URL(`../../../../examples/drag/${p}`, import.meta.url));
const PACKAGES = { shelf: readPackageDir(dir("shelf")), yard: readPackageDir(dir("yard")) };
const GLUE = { path: "workbench.js", text: readFileSync(dir("workbench.js"), "utf8") };

const load = async (packages = PACKAGES) => loadWorkbench({ packages, glue: GLUE }, env);
async function fixture() {
  const loaded = await load();
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`), []);
  const f = frames();
  const session = createSession(loaded, { requestFrame: f.requestFrame, onProblem: (m) => assert.fail(m) });
  session.start();
  let ms = 0;
  const run = (n = 4) => { for (let i = 0; i < n; i++) f.tick((ms += 50)); };
  run();
  const state = (part) => session.page.run.state(part);
  const log = () => session.page.run.log.inputs.filter((e) => e.kind === "control");
  const send = (part, value, phase = "commit") => session.viewEvent(part, "wb-control", { control: "move", value, phase }, part === "list" ? "list" : "lot");
  return { loaded, session, run, state, log, send };
}

test("two parts' record Controls of one name are each part's own, with the input's seam", async () => {
  const loaded = await load();
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error" || d.code.startsWith("W")).map((d) => `${d.code} ${d.message}`), []);
  const controls = loaded.composed.parts.find((p) => p.name === "page").controls;
  assert.deepEqual(Object.keys(controls), ["list.move", "lot.move"]);
  assert.equal(controls["list.move"].records, "delta");
  assert.equal(controls["lot.move"].seam, "Event<{ id: f64, to: point2@lot, phase: 'preview' | 'commit' | 'cancel' | 'outside' = 'commit' }>");
  // the record is in the part's own frame: the wire converts nothing
  assert.deepEqual(loaded.composed.wires.map((w) => [w.from, w.to, w.convert]), [["page.out.list.move", "list.in.move", []], ["page.out.lot.move", "lot.in.move", []]]);
});

test("a view's click sends the record: it is logged as sent, and delivered with the input's defaults", async () => {
  const b = await fixture();
  assert.deepEqual(b.send("list", { id: 2 }), []);
  b.run();
  assert.deepEqual(b.state("list").books.map((x) => x.starred), [false, true, false]);
  assert.deepEqual(b.log().map((e) => [e.part, e.name, e.value]), [["page", "list.move", { id: 2 }]]);
});

test("a point in the part's frame arrives as it was sent", async () => {
  const b = await fixture();
  assert.deepEqual(b.send("lot", { id: 1, to: [33, 12] }), []);
  b.run();
  assert.deepEqual([b.state("lot").trucks[0].x, b.state("lot").trucks[0].y], [33, 12]);
  assert.equal(b.state("list").books.every((x) => !x.starred), true, "the other part's Control of that name did not move");
});

test("N012: an unknown field, a missing field with no default and a wrong type are refused and not logged", async () => {
  const b = await fixture();
  for (const [part, value, said] of [
    ["list", { id: 1, shelves: 2 }, /shelves/],
    ["list", { shelf: 2 }, /'id' is missing/],
    ["list", { id: "one" }, /'id'/],
    ["list", { id: 1, phase: "done" }, /'phase'/],
    ["lot", { id: 1 }, /'to' is missing/],
    ["lot", { id: 1, to: [1] }, /'to'/],
  ]) {
    const refused = b.send(part, value);
    assert.deepEqual(refused.map((d) => d.code), ["N012"], JSON.stringify(value));
    assert.match(refused[0].message, said);
    assert.deepEqual(b.session.viewJudge(part, "wb-control", { control: "move", value, phase: "commit" }, part).map((d) => d.code), ["N012"], "the judge says what the event is refused with");
  }
  assert.equal(b.log().length, 0);
  // a number has no declared range: the step checks it
  assert.deepEqual(b.send("list", { id: 999999 }), []);
});

test("its records are carried in order and never folded or dropped, past what a step takes", async () => {
  const b = await fixture();
  // 41 clicks on one book in one display frame, and the step takes at most 32: an odd count leaves it starred
  for (let i = 0; i < 41; i++) assert.deepEqual(b.send("list", { id: 1 }), []);
  b.run(8);
  assert.equal(b.state("list").books[0].starred, true);
  const stats = b.session.page.run.stats();
  assert.deepEqual([Object.values(stats.carried), stats.overflow, stats.dropped], [[9], {}, {}]);
});

test("a replay of the log reaches the same state", async () => {
  const b = await fixture();
  b.send("lot", { id: 2, to: [10, 10], phase: "preview" }, "preview");
  b.send("list", { id: 3, shelf: 2 });
  b.run();
  const again = replay(b.loaded.composed, { runtimes: b.loaded.runtimes, packages: b.loaded.packages.map((p) => p.loaded) }, b.session.page.run.record());
  assert.deepEqual(again.diagnostics, []);
});

test("the controls view draws nothing for a record Control", async () => {
  const b = await fixture();
  assert.deepEqual(b.session.forms(), []);
});

test("the load check judges a click's record by the same judge (W009), and names an unknown field (W005)", async () => {
  const bad = await plant(PACKAGES.shelf, "shelf-list.js", (t) => t.replace(`wb-value='{"id":\${b.id}}'`, `wb-value='{"id":"\${b.id}"}'`));
  const found = (await load({ ...PACKAGES, shelf: bad })).diagnostics.filter((d) => d.code.startsWith("W"));
  assert.deepEqual([...new Set(found.map((d) => d.code))], ["W009"]);
  assert.match(found[0].message, /N012/);
  const unknown = await plant(PACKAGES.shelf, "shelf-list.js", (t) => t.replace(`wb-value='{"id":\${b.id}}'`, `wb-value='{"book":\${b.id}}'`));
  const named = (await load({ ...PACKAGES, shelf: unknown })).diagnostics.filter((d) => d.code.startsWith("W"));
  assert.ok(named.some((d) => d.code === "W005" && /'book'/.test(d.message)), JSON.stringify(named));
});
