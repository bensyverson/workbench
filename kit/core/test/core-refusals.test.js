// @ts-nocheck: reaches into the examples' loaded records.
// A write, an undo, a redo or an open either succeeds, with the text, the history, the load list and the run all
// describing the same thing, or is refused with nothing moved and the refusal listed.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createSession } from "../../page/host/session.js";
import { replay } from "../../run/index.js";
import { GOOD, BROKEN, EDITED, UNWIRED, MOVED, bench, survey, opened, test_, rover, fused, heard, kept, added } from "./core-fixture.js";

/** Makes runs that cannot be made once `broken.on` is set. */
function unmakeable() {
  const broken = { on: false };
  const create = (loaded, options) => { if (broken.on) throw new Error("injected"); return createSession(loaded, options); };
  return { broken, create };
}
/** Makes runs whose `method` throws once `broken.on` is set. */
function breaking(method) {
  const broken = { on: false };
  const create = (loaded, options) => {
    const session = createSession(loaded, options);
    const made = session[method];
    session[method] = (...args) => { if (broken.on) throw new Error("injected"); return made(...args); };
    return session;
  };
  return { broken, create };
}
const said = (b, source, pattern) => assert.ok(b.listed(source).some((d) => pattern.test(d.message)), JSON.stringify(b.core.diagnostics()));

// ---- an open ----

test("an open no run can be made of says why the workbench does not run, and does not reject", async () => {
  const { broken, create } = unmakeable();
  const b = bench({ createSession: create });
  b.core.add(survey());
  broken.on = true;
  await b.core.open();
  assert.deepEqual([b.core.status, b.core.run, b.core.text, b.core.loaded.source], ["unrunnable", null, GOOD, GOOD]);
  said(b, "host", /no run could be made.*injected/s);
  assert.ok(b.notices.includes("status") && b.notices.includes("diagnostics"));
  broken.on = false;
  assert.equal((await b.core.apply(EDITED)).ok, true);
  assert.equal(b.core.status, "running", "a text a run can be made of runs");
});

test("a failed test no run can be made of says so too", async () => {
  const { broken, create } = unmakeable();
  const b = bench({ createSession: create });
  b.core.add({ packages: { rover: rover([test_("wrong", 99)]) } });
  await b.core.open();
  await b.core.runTests();
  const { package: pkg, results: [result] } = b.core.tests.packages[0];
  broken.on = true;
  await b.core.openTest(pkg, result, 1);
  assert.equal(b.core.run, null);
  said(b, "host", /no run could be made.*injected/s);
});

test("a run whose start threw is listed and still heard", async () => {
  const { broken, create } = breaking("start");
  const b = bench({ createSession: create });
  b.core.add(survey());
  broken.on = true;
  await b.core.open();
  assert.equal(b.core.status, "running");
  said(b, "host", /starting the run threw.*injected/s);
  heard(b.core);
});

test("a failed test's run whose seek threw is listed and still heard", async () => {
  const { broken, create } = breaking("seek");
  const b = bench({ createSession: create });
  b.core.add({ packages: { rover: rover([test_("wrong", 99)]) } });
  await b.core.open();
  await b.core.runTests();
  const { package: pkg, results: [result] } = b.core.tests.packages[0];
  broken.on = true;
  await b.core.openTest(pkg, result, 1);
  said(b, "host", /starting the run threw.*injected/s);
  heard(b.core);
});

// ---- a new run ----

test("a text no run can be made of is refused: text, history, run and the list stay as they were", async () => {
  const { broken, create } = unmakeable();
  const b = await opened(GOOD, { createSession: create });
  const was = kept(b), listed = b.core.diagnostics();
  broken.on = true;
  const r = await b.core.apply(UNWIRED);
  broken.on = false;
  assert.equal(r.ok, false);
  assert.match(r.diagnostics[0].message, /injected/);
  assert.deepEqual(kept(b), was);
  assert.deepEqual(added(b, listed), [["editor", "error"]]);
  heard(b.core);
  assert.equal((await b.core.apply(UNWIRED)).ok, true, "a text a run can be made of still goes in");
  assert.notEqual(b.core.run, was.run);
});

test("a new run that cannot be made on an undo or a redo leaves the history where it was", async () => {
  const { broken, create } = unmakeable();
  const b = await opened(GOOD, { createSession: create });
  const refused = async (step) => {
    const was = kept(b);
    broken.on = true;
    const r = await b.core[step]();
    broken.on = false;
    assert.equal(r.ok, false, step);
    assert.deepEqual(kept(b), was, step);
    assert.equal((await b.core[step]()).ok, true, step);
  };
  await b.core.apply(UNWIRED);
  await refused("undo");
  assert.equal(b.core.text, GOOD);
  await refused("redo");
  assert.equal(b.core.text, UNWIRED);
});

test("a new run whose start threw is in force all the same: its text is kept, and the throw is listed", async () => {
  const { broken, create } = breaking("start");
  const b = await opened(GOOD, { createSession: create });
  broken.on = true;
  const r = await b.core.apply(UNWIRED);
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.deepEqual([b.core.text, b.core.canUndo, b.core.loaded.source], [UNWIRED, true, UNWIRED]);
  said(b, "host", /starting the new run threw: .*injected/s);
  heard(b.core);
});

// ---- an edit in place ----

/** The survey with the fused rover, open, with the fuse set to `at` for the test's length. */
async function fusedOpen(t, at) {
  const b = bench();
  b.core.add(await fused());
  await b.core.open();
  t.after(() => { delete globalThis.roverFuse; });
  globalThis.roverFuse = at;
  return b;
}
/** What the run holds that a refused edit must not touch. */
const ran = (core) => ({ record: core.run.page.run.record(), builds: core.run.page.run.builds.length, listed: core.run.page.run.diagnostics.length, inForce: core.run.textInForce(), recordOf: core.run.recordOf("scout") });

test("an edit in place that the run cannot rebuild by is refused, with nothing moved and the reason listed", async (t) => {
  const b = await fusedOpen(t, 25);
  const was = kept(b), run = ran(b.core), listed = b.core.diagnostics();
  const r = await b.core.apply(MOVED);
  assert.equal(r.ok, false, JSON.stringify(r));
  assert.match(r.diagnostics[0].message, /scout.*the fuse blew/s);
  assert.equal(r.diagnostics[0].code, "N004");
  assert.deepEqual(kept(b), was);
  assert.deepEqual(ran(b.core), run, "nothing was logged: the run's record is as it was");
  assert.deepEqual(added(b, listed), [["editor", "error"]]);
  // the run goes on, replays, and still takes an edit it can rebuild by
  b.core.run.page.run.runUntil(1);
  assert.equal((await b.core.apply(EDITED)).ok, true);
  assert.equal(b.core.run.textInForce(), true);
  assert.equal(b.core.run, was.run);
});

test("a refused edit in place leaves the later history a scrub kept, and the log replays", async (t) => {
  const b = await fusedOpen(t, 25);
  const session = b.core.run;
  session.page.run.runUntil(1);
  session.scrub(0.5);
  const later = String(session.page.run.later && session.page.run.later.n / session.page.run.later.d);
  const log = session.page.run.log;
  assert.equal((await b.core.apply(MOVED)).ok, false);
  assert.equal(String(session.page.run.later && session.page.run.later.n / session.page.run.later.d), later);
  assert.deepEqual(session.page.run.log, log);
  const { composed, runtimes, packages } = b.core.loaded;
  assert.equal(replay(composed, { runtimes, packages: packages.map((p) => p.loaded) }, session.page.run.record()).ok, true);
});

test("an undo and a redo the run cannot rebuild by leave the history where it was", async (t) => {
  const b = await fusedOpen(t, -1);
  assert.equal((await b.core.apply(MOVED)).ok, true);
  const refused = async (step, at) => {
    globalThis.roverFuse = at;
    const was = kept(b), run = ran(b.core);
    const r = await b.core[step]();
    assert.equal(r.ok, false, step);
    assert.deepEqual(kept(b), was, step);
    assert.deepEqual(ran(b.core), run, step);
    assert.match(b.listed("editor").at(-1).message, /the fuse blew/, step);
    globalThis.roverFuse = -1;
    assert.equal((await b.core[step]()).ok, true, step);
  };
  await refused("undo", 20);
  assert.equal(b.core.text, GOOD);
  await refused("redo", 25);
  assert.equal(b.core.text, MOVED);
});

test("a release written back that the run cannot rebuild by is refused", async (t) => {
  const b = await fusedOpen(t, 25);
  const was = kept(b);
  const r = await b.core.write({ part: "scout", to: "arg.scout.start:0.at", value: [25, 50] });
  assert.equal(r.ok, false, JSON.stringify(r));
  assert.match(r.diagnostics[0].message, /the fuse blew/);
  assert.deepEqual(kept(b), was);
  assert.equal((await b.core.write({ part: "scout", to: "arg.scout.start:0.at", value: [30, 50] })).ok, true);
});

// ---- a throw while a text is put in force ----

for (const step of ["apply", "undo", "redo"]) {
  test(`a throw while ${step} puts a text in force is a listed refusal, and nothing moves`, async () => {
    const { broken, create } = breaking("install");
    const b = await opened(GOOD, { createSession: create });
    if (step !== "apply") assert.equal((await b.core.apply(EDITED)).ok, true);
    if (step === "redo") assert.equal((await b.core.undo()).ok, true);
    const was = kept(b), listed = b.core.diagnostics();
    const act = () => (step === "apply" ? b.core.apply(EDITED) : b.core[step]());
    broken.on = true;
    const r = await act();
    broken.on = false;
    assert.equal(r.ok, false);
    assert.match(r.diagnostics[0].message, /injected/);
    assert.deepEqual(kept(b), was);
    assert.deepEqual(added(b, listed), [["editor", "error"]]);
    const again = await act();
    assert.deepEqual([again.ok, again.changed], [true, true], "the history was where it was");
  });
}

// ---- a listener that throws ----

/** Subscribes a listener that throws on `change`, once or every time, with `message()`. */
function thrower(core, change, { once = false, message = () => "boom" } = {}) {
  let n = 0;
  core.subscribe((c) => { if (c !== change || (once && n)) return; n += 1; throw new Error(message()); });
  return () => n;
}

test("a listener that throws after the new run is in front changes nothing of the write, and its throw is listed", async () => {
  const b = await opened();
  const seen = [];
  thrower(b.core, "diagnostics", { once: true });
  b.core.subscribe((change) => seen.push(change));
  const run = b.core.run;
  const r = await b.core.apply(UNWIRED);
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.notEqual(b.core.run, run);
  assert.deepEqual([b.core.text, b.core.loaded.source, b.core.canUndo], [UNWIRED, UNWIRED, true]);
  said(b, "host", /listener.*"diagnostics".*boom/);
  assert.ok(seen.includes("diagnostics") && seen.includes("text") && seen.includes("status"), "the other listeners are still told");
});

for (const change of ["status", "text", "diagnostics", "frame"]) {
  test(`a listener that always throws on ${change} fails no open, write or undo, and is listed once`, async () => {
    const b = bench();
    const times = thrower(b.core, change);
    b.core.add(survey());
    await b.core.open();
    assert.equal((await b.core.apply(UNWIRED)).ok, true);
    assert.equal((await b.core.undo()).ok, true);
    assert.equal((await b.core.apply(BROKEN)).ok, false);
    b.h.frames(3);
    assert.equal(b.core.text, GOOD);
    assert.ok(times() > 0);
    assert.equal(b.listed("host").filter((d) => new RegExp(`listener.*"${change}".*boom`).test(d.message)).length, 1, JSON.stringify(b.listed("host")));
  });
}

test("a listener whose throw reads differently every time does not go round for ever", async () => {
  const b = await opened();
  let n = 0;
  const times = thrower(b.core, "diagnostics", { message: () => `boom ${++n}` });
  b.core.problem("one");
  assert.ok(times() >= 1 && times() <= 2, String(times()));
  said(b, "host", /boom 1/);
});

test("a listener that throws on a tool's reveal does not fail it", async () => {
  const b = await opened();
  thrower(b.core, "selection");
  assert.equal(b.core.act({ name: "t", view: "v", acts: ["reveal"] }, "reveal", { file: "workbench.js", line: 1 }), true);
  said(b, "host", /"selection".*boom/);
});
