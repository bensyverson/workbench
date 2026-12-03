// @ts-nocheck: wraps the session's and the run's methods to make each step of a change throw.
// The one commit point of a change to what is in force: a throw injected at any step of an apply, a released control's
// write, an undo, a redo or an open, in place or as a new run, leaves the text, the history, the loaded text, the
// listed diagnostics and the run describing the same thing.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createSession } from "../../page/host/session.js";
import { env as real, mount } from "../../page/host/test/examples-fixture.js";
import { kilnPackage } from "../../page/host/test/tiles-fixture.js";
import { loadPreset, reloadText } from "../load.js";
import { GOOD, EDITED, UNWIRED, MOVED, bench, survey, opened, fused, settle } from "./core-fixture.js";

// the contract reads nothing the render check finds, and its throw is injected in front of this: the real check was a
// quarter of the file's time
const env = { ...real, renderCheck: async () => [] };

/** A text that changes two parts' records, so its install has more than one part to put in. */
const BOTH = EDITED.replace("at: [20, 50]", "at: [25, 50]");
const BOTH_UNWIRED = BOTH.replace("    .wire(ground.out.left, log.in.left)\n", "");

/** A point that throws the `nth` time it is reached while armed. */
function fuse() {
  const f = { point: null, nth: 1, seen: 0, fired: false };
  f.arm = (point, nth = 1) => Object.assign(f, { point, nth, seen: 0, fired: false });
  f.disarm = () => { f.point = null; };
  f.reach = (point) => {
    if (f.point !== point || ++f.seen !== f.nth) return;
    f.fired = true;
    throw new Error(`injected at ${point}`);
  };
  f.wrap = (on, name, point = name) => {
    const made = on[name];
    on[name] = (...args) => { f.reach(point); return made.apply(on, args); };
  };
  return f;
}

/** A Core on the survey whose every step goes through a fuse. */
async function rigged() {
  const f = fuse();
  const injected = { ...env };
  for (const name of ["makeUrl", "importUrl", "renderCheck"]) f.wrap(injected, name);
  const b = bench({
    env: injected,
    createSession: (loaded, options) => {
      f.reach("createSession");
      const session = createSession(loaded, options);
      for (const name of ["start", "stop", "seek", "install", "textInForce", "recordOf", "restore", "unstarted"]) f.wrap(session, name);
      f.wrap(session.page, "dropDrags");
      f.wrap(session.page, "status");
      for (const name of ["dropLater", "rebuildNow", "inputNow"]) f.wrap(session.page.run, name);
      return session;
    },
  });
  b.core.add(survey());
  await b.core.open();
  assert.equal(b.core.status, "running");
  return { ...b, f };
}

/** What a text says of the two values the edits move. */
const saysOf = (text) => ({ reach: Number(/"reach", \{ value: (\d+)/.exec(text)[1]), start: Number(/\.start\(\{ at: \[(\d+)/.exec(text)[1]) });
/** What the run holds of them. */
const holds = (run) => ({ reach: run.recordOf("ground").params.reach.value, start: run.recordOf("scout").start.at[0] });

/** The text, the loaded text, the load list and the run describe one thing. */
function agrees(core, where) {
  assert.equal(core.loaded.source, core.text, `${where}: the loaded text is not the text`);
  const listed = new Set(core.diagnostics().map((d) => d.text));
  assert.ok(core.loaded.diagnostics.every((d) => listed.has(d.text)), `${where}: the load list`);
  if (!core.run) return;
  assert.deepEqual(holds(core.run), saysOf(core.text), `${where}: the run's records are not the text's`);
  assert.equal(core.run.textInForce(), true, `${where}: textInForce`);
}

const standing = (core) => ({ text: core.text, canUndo: core.canUndo, canRedo: core.canRedo, run: core.run, log: core.run && JSON.stringify(core.run.page.run.log) });

/**
 * One change with a throw at `point`: it either succeeds, with `to` in force, or is refused with nothing moved and the
 * refusal listed; either way everything agrees, and the same change then goes through or is already in force.
 */
async function holdsContract({ core, f }, act, { to, steps }, point, nth) {
  const where = `${point}${nth > 1 ? ` #${nth}` : ""}`;
  const was = standing(core), listed = core.diagnostics().length;
  f.arm(point, nth);
  let r;
  try { r = await act(); } catch (e) { assert.fail(`${where}: rejected: ${e.message}`); } finally { f.disarm(); }
  if (!f.fired) return false;
  agrees(core, where);
  if (r.ok) assert.deepEqual([core.text, core.canUndo, core.canRedo], [to, ...steps], `${where}: ok, and the text or its history is not in force`);
  else {
    assert.deepEqual(standing(core), was, `${where}: refused, and something moved`);
    assert.ok(core.diagnostics().length > listed, `${where}: the refusal is not listed`);
    const again = await act();
    assert.deepEqual([again.ok, again.changed], [true, true], `${where}: it does not go through afterward: ${JSON.stringify(again)}`);
    agrees(core, `${where}, again`);
    assert.equal(core.text, to, `${where}, again`);
  }
  return true;
}

const IN_PLACE = [["makeUrl"], ["importUrl"], ["renderCheck"], ["install"], ["rebuildNow"], ["dropLater"], ["dropDrags"], ["status"]];
const NEW_RUN = [["makeUrl"], ["importUrl"], ["renderCheck"], ["install"], ["createSession"], ["unstarted"], ["stop"], ["start"], ["status"]];

/** The changes, each with how it gets ready, what it does and the text it leaves. */
const CHANGES = {
  apply: (edit) => ({ ready: async () => {}, act: (core) => core.apply(edit), to: edit, steps: [true, false] }),
  undo: (edit) => ({ ready: async (core) => { await core.apply(edit); }, act: (core) => core.undo(), to: GOOD, steps: [false, true] }),
  redo: (edit) => ({ ready: async (core) => { await core.apply(edit); await core.undo(); }, act: (core) => core.redo(), to: edit, steps: [true, false] }),
};

/** An undo's and a redo's: where their path differs from an apply's, which is where the history moves. */
const STEPPED = { "in place": [["renderCheck"], ["install"], ["rebuildNow"], ["status"]], "as a new run": [["createSession"], ["start"], ["status"]] };

for (const [shape, edit, points] of [["in place", BOTH, IN_PLACE], ["as a new run", BOTH_UNWIRED, NEW_RUN]]) {
  for (const [name, change] of Object.entries(CHANGES)) {
    for (const [point, nth = 1] of name === "apply" ? points : STEPPED[shape]) {
      test(`${name} ${shape} with a throw at ${point}${nth > 1 ? ` #${nth}` : ""} keeps the contract`, async () => {
        const b = await rigged();
        const c = change(edit);
        await c.ready(b.core);
        assert.ok(await holdsContract(b, () => c.act(b.core), c, point, nth), `${point} is not reached`);
      });
    }
  }
}

test("a throw from `may` refuses the apply", async () => {
  const b = await rigged();
  const was = standing(b.core);
  const r = await b.core.apply(BOTH, undefined, () => { throw new Error("injected at may"); });
  assert.equal(r.ok, false);
  assert.deepEqual(standing(b.core), was);
  agrees(b.core, "may");
});

test("an unchanged apply whose textInForce throws is a listed refusal, not a rejection", async () => {
  const b = await rigged();
  b.f.arm("textInForce");
  const r = await b.core.apply(GOOD);
  b.f.disarm();
  assert.equal(r.ok, false, JSON.stringify(r));
  assert.ok(b.listed("editor").some((d) => /injected at textInForce/.test(d.message)));
  agrees(b.core, "textInForce");
});

// ---- a released control ----

/** A view's release of the rover's start: the preview is logged, then the text is written. */
async function release(core, x = 30) {
  assert.deepEqual(core.run.viewEvent("scout", "wb-edit", { to: "arg.scout.start:0.at", value: [x, 50] }), []);
  await settle();
}

// an install puts its rebuilds in through rebuildNow, all at one stamp, with no inputNow of its own (kit/run's
// rebuild-now.test.js throws part way through one)
for (const [point, nth = 1] of [["recordOf"], ["importUrl"], ["install"], ["rebuildNow"], ["status"]]) {
  test(`a released control with a throw at ${point}${nth > 1 ? ` #${nth}` : ""} keeps the contract`, async () => {
    const b = await rigged();
    b.f.arm(point, nth);
    await release(b.core);
    b.f.disarm();
    assert.ok(b.f.fired, `${point} is not reached`);
    agrees(b.core, point);
    if (b.core.text === GOOD) assert.ok(b.listed("editor").length > 0, `${point}: refused, and not listed`);
    await release(b.core, 35);
    agrees(b.core, `${point}, again`);
    assert.equal(saysOf(b.core.text).start, 35);
  });
}

// ---- a part that cannot start ----

/** The survey with the fused rover, open, with the fuse set to `at` for the test's length. */
async function fusedOpen(t, at) {
  const b = bench({ env });
  b.core.add(await fused());
  t.after(() => { delete globalThis.roverFuse; });
  globalThis.roverFuse = at;
  await b.core.open();
  return b;
}
const unwired = (text) => text.replace("    .wire(ground.out.left, log.in.left)\n", "");

test("an edit as a new run whose part cannot start is refused, as the same edit in place is", async (t) => {
  const b = await fusedOpen(t, 25);
  const was = standing(b.core);
  const inPlace = await b.core.apply(MOVED);
  const asNew = await b.core.apply(unwired(MOVED));
  for (const r of [inPlace, asNew]) {
    assert.equal(r.ok, false, JSON.stringify(r));
    assert.deepEqual([r.diagnostics[0].code, /scout.*the fuse blew/s.test(r.diagnostics[0].message)], ["N004", true], r.diagnostics[0].message);
  }
  assert.deepEqual(standing(b.core), was);
  assert.equal((await b.core.apply(UNWIRED)).ok, true, "a new run whose parts all start is taken");
});

test("a workbench whose part cannot start opens, says why, and still takes an edit that leaves that part alone", async (t) => {
  const b = await fusedOpen(t, 20);
  assert.equal(b.core.status, "running");
  assert.equal(b.core.run.page.run.stopped("scout").code, "N004");
  assert.ok(b.listed("run").some((d) => /the fuse blew/.test(d.message)));
  assert.equal((await b.core.apply(EDITED)).ok, true, "in place");
  const asNew = await b.core.apply(unwired(EDITED));
  assert.equal(asNew.ok, true, `as a new run: ${JSON.stringify(asNew)}`);
});

// ---- other places two holders of what is in force could part ----

test("while an undo builds, the history has not moved", async () => {
  const injected = { ...env };
  let during = null, b = null;
  injected.importUrl = (url) => { if (during) during.push([b.core.text, b.core.canUndo, b.core.canRedo]); return env.importUrl(url); };
  b = bench({ env: injected });
  b.core.add(survey());
  await b.core.open();
  await b.core.apply(EDITED);
  during = [];
  await b.core.undo();
  assert.deepEqual(during[0], [EDITED, true, false]);
});

test("a write whose workbench is replaced while it builds is not answered ok", async () => {
  const injected = { ...env };
  let hold = null, go = null;
  injected.importUrl = async (url) => { const held = hold; hold = null; await held; return env.importUrl(url); };
  const b = await opened(GOOD, { env: injected });
  hold = new Promise((resolve) => { go = resolve; });
  const writing = b.core.apply(EDITED);
  await settle();
  b.core.add(survey(GOOD));
  await b.core.open();
  go();
  const r = await writing;
  assert.deepEqual([r.ok, r.stale, b.core.text], [false, true, GOOD]);
});

test("a sweep after an edit in place runs the text in force", async () => {
  const w = await loadPreset({ packages: { kiln: await kilnPackage() }, package: "kiln", example: "examples/firing.js" }, env);
  const { s } = mount(w);
  const runs = s.snapshot().parts[0].tiles.flatMap((x) => x.body).find((c) => c.kind === "runs");
  const spec = { ...runs.spec, from: 400, to: 400, steps: 2, seconds: 1 };
  assert.equal((await s.sweep("firing", spec)).points[0].y > 300, true);
  assert.equal(s.install(await reloadText(w, w.source.replace(".cap(1200)", ".cap(100)"), env)).ok, true);
  assert.equal((await s.sweep("firing", spec)).points[0].y, 100);
});

// ---- an open ----

for (const point of ["makeUrl", "importUrl", "renderCheck", "createSession", "stop", "start", "status"]) {
  test(`an open with a throw at ${point} keeps the contract`, async () => {
    const b = await rigged();
    const was = { opened: b.core.opened, text: b.core.text, run: b.core.run };
    b.core.add(survey(BOTH));
    const listed = b.core.diagnostics().length;
    b.f.arm(point);
    try { await b.core.open(); } catch (e) { assert.fail(`${point}: rejected: ${e.message}`); } finally { b.f.disarm(); }
    assert.ok(b.f.fired, `${point} is not reached`);
    assert.notEqual(b.core.status, "loading", point);
    if (b.core.opened === was.opened) assert.deepEqual([b.core.text, b.core.run], [was.text, was.run], `${point}: refused, and something moved`);
    else if (b.core.text !== null) {
      assert.equal(b.core.loaded.source, b.core.text, point);
      if (b.core.run) agrees(b.core, point);
    }
    // what a load makes of its own throw is its diagnostics; every other throw is listed
    assert.ok(b.core.diagnostics().length > listed, `${point}: not listed`);
    await b.core.open();
    assert.equal(b.core.text, BOTH);
    agrees(b.core, `${point}, again`);
  });
}
