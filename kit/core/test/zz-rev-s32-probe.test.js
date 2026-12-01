// Red probes of review rev-s32's filed findings, each `todo` until its fix. The first passes since S128 refuses its trigger.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCore } from "../core.js";
import { hashText } from "../../package/hash.js";
import { createSession } from "../../page/host/session.js";
import { headless } from "../../page/host/view-check.js";
import { env, surveyPackages, surveyGlue, SURVEY } from "../../page/host/test/examples-fixture.js";

const GOOD = surveyGlue();
const EDITED = GOOD.replace('"reach", { value: 6', '"reach", { value: 7');
// a shape the run cannot take as an edit, so it needs a new run
const UNWIRED = GOOD.replace("    .wire(ground.out.left, log.in.left)\n", "");

/** The survey with a rover whose runtime's clock refuses a speed over 70. */
async function fussy() {
  const packages = surveyPackages();
  const files = { ...packages.rover };
  const runtime = String(files["rover.runtime.js"]).replace("clock: () => ({ tick: 1 / 30 })", "clock: (record) => ({ tick: record.params.speed.value > 70 ? 0 : 1 / 30 })");
  const manifest = JSON.parse(String(files["wb-package.json"]));
  manifest.files["rover.runtime.js"] = await hashText(runtime);
  return { glue: { path: SURVEY.glue, text: GOOD }, packages: { ...packages, rover: { ...files, "rover.runtime.js": runtime, "wb-package.json": JSON.stringify(manifest, null, 2) } } };
}

async function opened(make = createSession) {
  const core = createCore({ env, requestFrame: headless().requestFrame, createSession: make });
  core.add(await fussy());
  await core.open();
  return core;
}

test("an edit in place that the run cannot rebuild by is not answered ok over the old record", { todo: "MQWuh4" }, async () => {
  const core = await opened();
  const text = GOOD.replace('"speed", { value: 30', '"speed", { value: 75');
  assert.notEqual(text, GOOD);
  const r = await core.apply(text);
  const run = /** @type {NonNullable<typeof core.run>} */ (core.run);
  // either refused with nothing moved, or in force and run
  assert.ok(r.ok ? run.textInForce() : core.text === GOOD, JSON.stringify({ ok: r.ok, textInForce: run.textInForce(), listed: core.diagnostics() }));
});

test("a listener that throws after the new run is in front does not leave the old text over it", { todo: "99Lc9C" }, async () => {
  const core = await opened();
  let on = true;
  core.subscribe((change) => { if (on && change === "diagnostics") { on = false; throw new Error("listener"); } });
  const run = core.run;
  // either way, the text and the load must agree
  await core.apply(UNWIRED).catch(() => {});
  assert.notEqual(core.run, run);
  assert.equal(core.text, core.loaded?.source);
});

test("an undo whose install throws leaves the history where it was", { todo: "mWqTeq" }, async () => {
  let fail = false;
  const core = await opened((loaded, options) => {
    const session = createSession(loaded, options);
    const install = session.install;
    session.install = (next) => { if (fail) throw new Error("install threw"); return install(next); };
    return session;
  });
  await core.apply(EDITED);
  fail = true;
  await core.undo().catch(() => {});
  fail = false;
  // nothing was undone, so there is nothing to redo
  const r = await core.redo();
  assert.equal(r.ok && r.changed, false);
});
