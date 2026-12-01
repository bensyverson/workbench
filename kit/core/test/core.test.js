// @ts-nocheck: reaches into the examples' loaded records.
// The Core (kit/core/core.js) with no page: frames ticked by hand. The workbenches are the living examples
// (examples/survey and examples/lens), neither a founding one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCore } from "../core.js";
import { hashText } from "../../package/hash.js";
import { createSession } from "../../page/host/session.js";
import { headless } from "../../page/host/view-check.js";
import { env, surveyPackages, surveyGlue, lensPackage, SURVEY } from "../../page/host/test/examples-fixture.js";

const GOOD = surveyGlue();
const BROKEN = GOOD.replace(".part(log)", ".part(nope)");
const EDITED = GOOD.replace('"reach", { value: 6', '"reach", { value: 7');
const settle = async () => { for (let i = 0; i < 10; i++) await new Promise((r) => setTimeout(r, 0)); };

/** A core whose frames are ticked by hand, with every run it made and every notice it gave. */
function bench(o = {}) {
  const h = headless();
  const made = [], notices = [];
  const core = createCore({
    env, requestFrame: h.requestFrame,
    createSession: (loaded, options) => { const session = createSession(loaded, options); made.push({ session, options }); return session; },
    ...o,
  });
  core.subscribe((change) => notices.push(change));
  return { core, h, made, notices, listed: (source) => core.diagnostics().filter((d) => d.source === source) };
}
const survey = (text = GOOD) => ({ packages: surveyPackages(), glue: { path: SURVEY.glue, text } });
async function opened(text = GOOD, o = {}) {
  const b = bench(o);
  b.core.add(survey(text));
  await b.core.open();
  return b;
}

// the rover starts at x = 20 and drives 30 m a second: from 0.5 s to 1 s it reaches 36
const EAST = { up: false, down: false, left: false, right: true };
const test_ = (name, x) => ({ name, example: "examples/scout.js", inputs: [{ T: 0.5, in: "drive", value: EAST }], expect: [{ at: 1, state: { x } }] });
/** The rover package with these tests, its manifest changed by `change`. */
function rover(tests, change = (m) => m) {
  const files = surveyPackages(["rover"]).rover;
  const manifest = change({ ...JSON.parse(String(files["wb-package.json"])), tests });
  const kept = Object.entries(files).filter(([path]) => !(path.endsWith(".js") && !(path in manifest.files)));
  return { ...Object.fromEntries(kept), "wb-package.json": JSON.stringify(manifest, null, 2) };
}
const noRuntime = (m) => ({ ...m, entry: { ...m.entry, runtime: undefined }, files: Object.fromEntries(Object.entries(m.files).filter(([p]) => p !== "rover.runtime.js")) });
/** A core on the rover's packages alone, its tests run: one fails. */
async function tested() {
  const b = bench();
  b.core.add({ packages: { rover: rover([test_("wrong", 99)]) } });
  await b.core.open();
  await b.core.runTests();
  const { package: pkg, results: [result] } = b.core.tests.packages[0];
  return { ...b, pkg, result, openFailed: () => b.core.openTest(pkg, result, 1) };
}

test("a core with nothing opened is empty", () => {
  const { core } = bench();
  assert.equal(core.status, "empty");
  assert.deepEqual([core.loaded, core.run, core.text, core.canUndo, core.canRedo], [null, null, null, false, false]);
  assert.deepEqual(core.diagnostics(), []);
});

test("a text that does not build is unbuilt; applying a good one gives a run, and the history is intact", async () => {
  const b = await opened(BROKEN);
  const { core } = b;
  assert.equal(core.status, "unbuilt");
  assert.equal(core.run, null);
  assert.equal(core.text, BROKEN);
  assert.ok(b.listed("composition").some((d) => d.code === "H005"), JSON.stringify(core.diagnostics()));

  const r = await core.apply(GOOD);
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal(core.status, "running");
  // the survey is driven with keys, so it waits for the page's one gesture
  core.run.page.unlock();
  b.h.frames(5);
  assert.ok(core.run.page.status().seconds > 0, "the run moves with the frames");
  assert.equal(core.text, GOOD);
  assert.equal(core.canUndo, true);
  assert.deepEqual(b.listed("composition").filter((d) => d.code === "H005"), [], "the load's list is the new text's");
  assert.ok(b.listed("editor").some((d) => /nothing is running: the page started a new run/.test(d.message)));

  const run = core.run;
  assert.equal((await core.apply(EDITED)).ok, true);
  assert.equal(core.run, run, "a text the run can take is installed in it");
  assert.equal((await core.undo()).ok, true);
  assert.equal(core.text, GOOD);
  const back = await core.undo();
  assert.equal(back.ok, false, "the first text still does not build");
  assert.equal(core.text, GOOD);
  assert.ok(b.listed("editor").some((d) => d.code === "H012"));
  assert.equal((await core.redo()).ok, true);
  assert.equal(core.text, EDITED);
});

test("a text that does not build keeps the run and the text, and its refusal is listed", async () => {
  const b = await opened();
  const run = b.core.run;
  const r = await b.core.apply(BROKEN);
  assert.equal(r.ok, false);
  assert.deepEqual([b.core.status, b.core.run === run, b.core.text, b.core.canUndo], ["running", true, GOOD, false]);
  assert.ok(b.listed("editor").length > 0);
});

test("a load keeps the package files it was given, those of a package that did not load too", async () => {
  const packages = { ...surveyPackages(), tally: { "wb-package.json": "{}" } };
  const b = bench();
  b.core.add({ packages, glue: { path: SURVEY.glue, text: GOOD } });
  await b.core.open();
  assert.equal(b.core.loaded.packages.some((p) => p.label === "tally"), false);
  assert.deepEqual(b.core.loaded.given, packages);
  const { core } = await opened();
  assert.equal((await core.apply(EDITED)).ok, true);
  assert.deepEqual(Object.keys(core.loaded.given), Object.keys(surveyPackages()));
});

test("a draft made from a text no longer in force by its turn is refused, and not listed", async () => {
  const b = await opened();
  const theirs = GOOD.replace('"reach", { value: 6', '"reach", { value: 8');
  const first = b.core.apply(theirs);
  const late = await b.core.apply(EDITED, GOOD);
  assert.equal((await first).ok, true);
  assert.deepEqual([late.ok, !late.ok && late.diagnostics[0].code], [false, "H012"]);
  assert.equal(b.core.text, theirs);
  assert.deepEqual(b.listed("editor"), []);
  assert.equal((await b.core.apply(EDITED, theirs)).ok, true);
  assert.equal(b.core.text, EDITED);
});

test("a workbench with a part that has no runtime is unrunnable, and packages alone are unbuilt", async () => {
  const b = bench();
  b.core.add({ packages: { rover: rover([], noRuntime) } });
  await b.core.openPreset("rover", "examples/scout.js");
  assert.equal(b.core.status, "unrunnable", JSON.stringify(b.core.diagnostics()));
  assert.equal(b.core.run, null);
  assert.ok(b.core.text.includes("rover"));
  await b.core.open();
  assert.deepEqual([b.core.status, b.core.text], ["unbuilt", null]);
});

test("subscribers are told what changed: the status, the text, the diagnostics and each frame", async () => {
  const b = bench();
  const seen = [];
  const off = b.core.subscribe((change) => seen.push(change === "status" ? `status ${b.core.status}` : change));
  b.core.add(survey());
  const p = b.core.open();
  assert.deepEqual(seen, ["status loading"]);
  await p;
  assert.ok(seen.includes("status running"), seen.join());
  assert.ok(seen.includes("text"));
  seen.length = 0;
  b.h.frames(3);
  assert.ok(seen.includes("frame"));
  assert.ok(!seen.includes("status running") && !seen.includes("text"), "only what differs");
  seen.length = 0;
  b.core.problem("one");
  assert.deepEqual(seen, ["diagnostics"]);
  off();
  b.core.problem("two");
  assert.deepEqual(seen, ["diagnostics"]);
});

test("the run's diagnostics are listed as its frames give them, beside what the host reported, which outlives a load", async () => {
  const b = await opened();
  b.core.problem("the host's");
  b.core.run.page.status = ((status) => () => ({ ...status(), page: [{ code: "H001", severity: "warning", message: "the page's" }] }))(b.core.run.page.status);
  b.h.frames(2);
  assert.ok(b.core.diagnostics().some((d) => d.code === "H001"));
  await b.core.open();
  assert.ok(b.listed("host").some((d) => d.message === "the host's"));
});

test("a Grip's release writes the text with no editor on the page, one undo step", async () => {
  const b = bench();
  b.core.add({ packages: { lens: lensPackage() } });
  await b.core.openPreset("lens", "examples/bench.js");
  b.h.frames(2);
  const grip = (phase, at) => assert.deepEqual(b.core.run.viewEvent("bench", "wb-grip", { grip: "radius", index: 0, at, phase }, "bench"), []);
  grip("preview", [42, 40]);
  grip("commit", [47, 40]);
  await settle();
  assert.match(b.core.text, /radius: 17, at: \[30, 40\]/);
  assert.equal(b.core.canUndo, true);
});

test("an earlier load's session reaches nothing: no commit, no problem, no refusal, no frame", async () => {
  const b = await opened();
  const old = b.made[0].options;
  await b.core.open();
  b.notices.length = 0;
  const before = [b.core.text, b.core.diagnostics().length, b.core.canUndo];
  old.onCommit({ part: "ground", to: "param.reach", value: 9 });
  old.onProblem("stale");
  old.onStage([{ code: "H012", severity: "error", message: "stale" }]);
  old.onFrame({ status: { page: [{ code: "H001", severity: "warning", message: "stale" }] } });
  await settle();
  assert.deepEqual([b.core.text, b.core.diagnostics().length, b.core.canUndo], before);
  assert.deepEqual(b.notices, []);
});

/** An env whose next import, once `hold()` is called, waits for `release()`. */
function held() {
  let wait = null, release = () => {};
  return {
    env: { ...env, importUrl: async (url) => { const w = wait; wait = null; if (w) await w; return env.importUrl(url); } },
    hold() { wait = new Promise((r) => { release = r; }); },
    release: () => release(),
  };
}

test("an edit still building when another workbench is opened reaches nothing", async () => {
  const slow = held();
  const b = await opened(BROKEN, { env: slow.env });
  slow.hold();
  const write = b.core.apply(GOOD);
  await settle();
  b.core.add({ packages: { lens: lensPackage() } });
  await b.core.openPreset("lens", "examples/bench.js");
  slow.release();
  await write;
  await settle();
  assert.equal(b.made.length, 1, "only the lens runs");
  assert.match(b.core.text, /lens\("bench"\)/);
  assert.equal(b.core.canUndo, false);
});

test("the text shown does not move while an undo is still building", async () => {
  const b = await opened();
  await b.core.apply(EDITED);
  b.notices.length = 0;
  const undo = b.core.undo();
  await Promise.resolve();
  await Promise.resolve();
  b.h.frames(1);
  assert.equal(b.core.text, EDITED);
  assert.ok(!b.notices.includes("text"));
  await undo;
  assert.equal(b.core.text, GOOD);
});

test("of two loads in flight the one asked last is the workbench", async () => {
  const slow = held();
  const b = bench({ env: slow.env });
  b.core.add(survey());
  slow.hold();
  const a = b.core.open();
  await settle();
  b.core.add({ packages: { lens: lensPackage() } });
  const lens = b.core.openPreset("lens", "examples/bench.js");
  await lens;
  slow.release();
  await a;
  assert.match(b.core.text, /lens\("bench"\)/);
  assert.equal(b.made.length, 1);
});

test("a load that throws is reported, and the workbench before it stays", async () => {
  const b = await opened();
  b.core.add({ packages: { bad: null } });
  await b.core.open();
  assert.ok(b.listed("host").some((d) => /loading threw/.test(d.message)), JSON.stringify(b.core.diagnostics()));
  assert.equal(b.core.status, "running");
  assert.equal(b.core.text, GOOD);
});

test("a package's tests run into the core's results, listed in the diagnostics, and another workbench empties them", async () => {
  const b = await tested();
  assert.deepEqual(b.core.tests.packages[0].results.map((r) => [r.name, r.ok]), [["wrong", false]]);
  assert.equal(b.core.tests.running, false);
  assert.ok(b.listed("tests").some((d) => d.code === "H006"));
  await b.core.open();
  assert.deepEqual(b.core.tests.packages, []);
  assert.deepEqual(b.listed("tests"), []);
});

test("tests still running when another workbench is opened are cancelled, and their results land nowhere", async () => {
  const slow = held();
  const b = bench({ env: slow.env });
  b.core.add({ packages: { rover: rover([test_("wrong", 99)]) } });
  await b.core.open();
  const progress = [];
  // the test's example import waits, so the tests are still running when the other workbench is in place
  slow.hold();
  const running = b.core.runTests(() => progress.push(b.core.tests.running));
  await settle();
  assert.equal(b.core.tests.running, true);
  await b.core.open();
  const said = progress.length;
  slow.release();
  await running;
  assert.deepEqual([b.core.tests.running, b.core.tests.packages, b.listed("tests")], [false, [], []]);
  assert.equal(progress.length, said);
});

test("a failed test opens paused at its instant, with the test's log, and keeps the results", async () => {
  const b = await tested();
  await b.openFailed();
  const { session, options } = b.made.at(-1);
  assert.equal(session.page.driver.paused, true);
  assert.equal(session.page.run.seconds, 1);
  assert.ok(options.run.inputs.length > 0);
  assert.equal(b.core.tests.packages.length, 1);
});

for (const [what, change] of [["does not build", (m) => ({ ...m, files: { ...m.files, "examples/scout.js": "sha256-wrong" } })], ["cannot run", noRuntime]]) {
  test(`a failed test whose example ${what} leaves nothing to the next load (b31uib)`, async () => {
    const b = await tested();
    b.core.add({ packages: { rover: rover([test_("wrong", 99)], change) } });
    await b.openFailed();
    assert.equal(b.core.run, null);
    b.core.add({ packages: { rover: rover([test_("wrong", 99)]) } });
    await b.core.openPreset("rover", "examples/scout.js");
    const { session, options } = b.made.at(-1);
    assert.equal(options.run, undefined, "no test's inputs or seed");
    assert.equal(session.page.run.seconds, 0, "not run to the test's instant");
    assert.deepEqual(b.core.tests.packages, [], "and no test results of the workbench before");
  });
}

test("a failed test whose example is not known is a reported problem", async () => {
  const b = await tested();
  await b.core.openTest(b.pkg, { ...b.result, name: "gone" }, 1);
  assert.ok(b.listed("host").some((d) => /test gone: its example is not known/.test(d.message)));
});

test("two cores share nothing", async () => {
  const a = await opened();
  const b = bench();
  a.core.problem("only a's");
  assert.deepEqual([b.core.status, b.core.diagnostics(), b.core.text], ["empty", [], null]);
});

test("the render check the host gives is listed with the load, and with each text put in force", async () => {
  let n = 0;
  const renderCheck = async () => { n += 1; return [{ code: "W009", severity: "error", message: `finding ${n}`, fix: "", view: { pkg: { label: "site" }, module: "./x.js" } }]; };
  const b = await opened(GOOD, { env: { ...env, renderCheck } });
  const findings = () => b.core.diagnostics().filter((d) => d.code === "W009").map((d) => d.message);
  assert.deepEqual(findings(), ["finding 1"]);
  await b.core.apply(EDITED);
  assert.deepEqual(findings(), ["finding 2"]);
});

/** A stopped session is final: starting it throws. */
const stopped = (session) => assert.throws(() => session.start(), /stopped/);

test("a run is stopped as the next load starts, and as another run replaces it", async () => {
  const slow = held();
  const b = await opened(BROKEN, { env: slow.env });
  await b.core.apply(GOOD);
  const first = b.core.run;
  // a text the run cannot take: a new run in its place
  assert.equal((await b.core.apply(GOOD.replace("    .wire(ground.out.left, log.in.left)\n", ""))).ok, true);
  const second = b.core.run;
  assert.notEqual(second, first);
  stopped(first);
  // another load, held: the run it will replace is stopped at once
  slow.hold();
  const load = b.core.open();
  await settle();
  stopped(second);
  // a run made while that load is held is stopped when the load is put in place
  assert.equal((await b.core.apply(GOOD)).ok, true);
  const third = b.core.run;
  assert.notEqual(third, second);
  slow.release();
  await load;
  stopped(third);
});

test("an edit refused after another workbench is opened lists nothing", async () => {
  const slow = held();
  const b = await opened(GOOD, { env: slow.env });
  slow.hold();
  const write = b.core.apply(BROKEN);
  await settle();
  b.core.add({ packages: { lens: lensPackage() } });
  await b.core.openPreset("lens", "examples/bench.js");
  slow.release();
  assert.equal((await write).ok, false);
  assert.deepEqual(b.listed("editor"), []);
});

/** Makes runs whose `method` throws once `broken.on` is set. */
function breaking(method) {
  const broken = { on: false };
  const create = (loaded, options) => {
    const session = createSession(loaded, options);
    if (broken.on) session[method] = () => { throw new Error("injected"); };
    return session;
  };
  return { broken, create };
}
/** Whether the run in front is still heard: a step of it is a frame notice. */
function heard(core) {
  const seen = [];
  core.subscribe((change) => seen.push(change));
  core.run.step();
  assert.ok(seen.includes("frame"), seen.join());
}

test("a run whose start threw is still heard", async () => {
  const { broken, create } = breaking("start");
  const b = bench({ createSession: create });
  b.core.add(survey());
  broken.on = true;
  await assert.rejects(b.core.open(), /injected/);
  heard(b.core);
});

test("a failed test's run whose seek threw is still heard", async () => {
  const { broken, create } = breaking("seek");
  const b = bench({ createSession: create });
  b.core.add({ packages: { rover: rover([test_("wrong", 99)]) } });
  await b.core.open();
  await b.core.runTests();
  const { package: pkg, results: [result] } = b.core.tests.packages[0];
  broken.on = true;
  await assert.rejects(b.core.openTest(pkg, result, 1), /injected/);
  heard(b.core);
});

test("apply, write, undo and redo say the step in force and the one before", async () => {
  const { core } = await opened();
  const a = await core.apply(EDITED);
  assert.equal(typeof a.step, "number");
  assert.notEqual(a.step, a.prior);
  const same = await core.apply(EDITED);
  assert.deepEqual([same.step, same.prior], [a.step, a.step]);
  const w = await core.write({ part: "ground", to: "param.reach", value: 9 });
  assert.equal(w.ok, true, JSON.stringify(w));
  assert.equal(w.prior, a.step);
  const u = await core.undo();
  assert.deepEqual([u.step, u.prior], [a.step, w.step]);
  const r = await core.redo();
  assert.deepEqual([r.step, r.prior], [w.step, a.step]);
});

test("an undo of one step is refused when another is in force, an equal text included", async () => {
  const b = await opened();
  const { core } = b;
  const mine = await core.apply(EDITED);
  await core.apply(GOOD);
  const theirs = await core.apply(EDITED);
  const late = await core.undo(mine.step);
  assert.deepEqual([late.ok, !late.ok && late.stale], [false, true]);
  assert.equal(core.text, EDITED);
  assert.deepEqual(b.listed("editor"), []);
  assert.equal((await core.undo(theirs.step)).ok, true);
  await core.undo();
  assert.equal((await core.undo(mine.step)).ok, true, "back at the step, it can be undone");
  assert.equal(core.text, GOOD);
});

// a shape the run cannot take as an edit, so it needs a new run
const UNWIRED = GOOD.replace("    .wire(ground.out.left, log.in.left)\n", "");

/** The survey with a rover whose runtime's clock refuses a speed over 70: it composes, and no run of it can be made. */
async function fussy() {
  const given = survey();
  const files = { ...given.packages.rover };
  const runtime = String(files["rover.runtime.js"]).replace("clock: () => ({ tick: 1 / 30 })", "clock: (record) => ({ tick: record.params.speed.value > 70 ? 0 : 1 / 30 })");
  const manifest = JSON.parse(String(files["wb-package.json"]));
  manifest.files["rover.runtime.js"] = await hashText(runtime);
  return { ...given, packages: { ...given.packages, rover: { ...files, "rover.runtime.js": runtime, "wb-package.json": JSON.stringify(manifest, null, 2) } } };
}

/** Everything that must not move when no new run can be made. */
const kept = ({ core }) => ({ text: core.text, canUndo: core.canUndo, canRedo: core.canRedo, run: core.run, source: core.loaded.source, load: core.loaded.diagnostics.map((d) => d.text) });
/** What `b` lists that it did not at `before`. */
const added = (b, before) => b.core.diagnostics().filter((d) => !before.some((x) => x.text === d.text)).map((d) => [d.source, d.severity]);

test("a text no run can be made of is refused: text, history, run and the list stay as they were", async () => {
  const b = bench();
  b.core.add(await fussy());
  await b.core.open();
  assert.equal(b.core.status, "running", JSON.stringify(b.core.diagnostics()));
  const was = kept(b), listed = b.core.diagnostics();
  const r = await b.core.apply(UNWIRED.replace('"speed", { value: 30', '"speed", { value: 75'));
  assert.equal(r.ok, false);
  assert.match(r.diagnostics[0].message, /N006/);
  assert.deepEqual(kept(b), was);
  assert.deepEqual(added(b, listed), [["editor", "error"]]);
  heard(b.core);
  assert.equal((await b.core.apply(UNWIRED)).ok, true, "a text a run can be made of still goes in");
  assert.notEqual(b.core.run, was.run);
});

test("a new run that cannot be made on an undo or a redo leaves the history where it was", async () => {
  let fail = false;
  const b = await opened(GOOD, { createSession: (loaded, options) => { if (fail) throw new Error("injected"); return createSession(loaded, options); } });
  const refused = async (step) => {
    const was = kept(b);
    fail = true;
    const r = await b.core[step]();
    fail = false;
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
  assert.ok(b.listed("host").some((d) => /starting the new run threw: .*injected/.test(d.message)), JSON.stringify(b.core.diagnostics()));
  heard(b.core);
});
