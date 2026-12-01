// What `wb` reads inside eval: the file, the live report, and kit/wb's show, check and headless play.
import { test } from "node:test";
import assert from "node:assert/strict";
import { opened, toolOn, sources, ENV } from "./fixture.js";
import { open, play, format, show, formatShow, check, formatCheck } from "../../wb/index.js";

const lit = (/** @type {unknown} */ v) => JSON.stringify(v);

test("source is the text in force", async () => {
  const b = await opened();
  const t = toolOn(b);
  assert.equal(await t.run("return wb.source();"), b.text.replace(/\n$/, "\n"));
});

test("report is the diagnostics in force and the live run, as plain data", async () => {
  const b = await opened("views");
  const t = toolOn(b);
  const report = JSON.parse(await t.run("return wb.report();"));
  assert.equal(report.file, "workbench.js");
  assert.equal(report.status, "running");
  assert.deepEqual(report.diagnostics, b.core.diagnostics());
  assert.deepEqual(report.run.parts, [{ name: "plot", state: "running" }, { name: "note", state: "running" }]);
  assert.equal(report.run.seconds, 0);
  assert.equal(report.run.halted, null);
  assert.equal(await t.run("const r = wb.report(); r.diagnostics.push(1); return wb.report().diagnostics.length;"), String(b.core.diagnostics().length));

  const broken = toolOn(await opened("views", (x) => x.replace(".part(note)", ".part(nope)")));
  const unbuilt = JSON.parse(await broken.run("return wb.report();"));
  assert.equal(unbuilt.status, "unbuilt");
  assert.equal(unbuilt.run, null);
  assert.ok(unbuilt.diagnostics.length);
});

for (const name of /** @type {const} */ (["survey", "views"])) {
  test(`show and its rows are kit/wb's of the text in force (${name})`, async () => {
    const b = await opened(name);
    const t = toolOn(b);
    const given = await sources(name);
    assert.equal(await t.run("return wb.text(await wb.show());"), formatShow(await show(given, ENV)));
    const parts = JSON.parse(await t.run("return (await wb.show()).parts.map((p) => p.name);"));
    assert.deepEqual(parts, (await show(given, ENV)).parts.map((p) => p.name));
  });

  test(`run plays the text in force headless, and its rows are kit/wb's (${name})`, async () => {
    const b = await opened(name);
    const t = toolOn(b);
    const given = await sources(name);
    const direct = await play(await open(given, ENV), { seconds: 1, state: true }, ENV);
    assert.equal(await t.run("return wb.text(await wb.run({ seconds: 1, state: true }));"), format(direct));
  });
}

test("check and its rows are kit/wb's", async () => {
  const b = await opened("views");
  const t = toolOn(b);
  assert.equal(await t.run("return wb.text(await wb.check());"), formatCheck(await check(await sources("views"), {}, ENV)));
});

test("run reads state and taps at an instant, and leaves the person's run alone", async () => {
  const b = await opened();
  const t = toolOn(b);
  const run = b.core.run;
  const read = JSON.parse(await t.run('const r = await wb.run({ seconds: 2, state: "scout", taps: ["scout.out.at"], at: 1 }); return r.read;'));
  assert.equal(read.state.length, 1);
  assert.equal(read.state[0].part, "scout");
  assert.equal(read.taps[0].address, "scout.out.at");
  assert.equal(b.core.run, run);
  assert.equal(run?.page.status().seconds, 0);
});

test("run of another text plays it without applying it", async () => {
  const b = await opened();
  const t = toolOn(b);
  const next = b.text.replace("start({ at: [20, 50] })", "start({ at: [90, 50] })");
  assert.equal(await t.run(`const r = await wb.run({ seconds: 1, state: "scout", text: ${lit(next)} }); return r.read.state[0].state.x;`), "90");
  assert.equal(b.core.text, b.text);
  assert.equal(b.core.canUndo, false);
  assert.equal(t.steps[0].changed, false);

  const out = await t.run(`return wb.text(await wb.run({ text: ${lit(b.text.replace(".part(log)", ".part(nope)"))} }));`);
  assert.match(out, /workbench\.js:\d+: /);
  assert.match(out, /not played: the workbench did not build/);
});

test("run refuses what it cannot read, in the options' own names", async () => {
  const t = toolOn(await opened());
  for (const [options, wanted] of [
    ["{ frames: 3 }", /takes \{ seconds, state, taps, at, text \}, not "frames"/],
    ["{ seconds: -1 }", /seconds/],
    ["{ taps: 'scout.out.at' }", /taps/],
    ["{ at: 1 }", /state or taps/],
    ["{ state: true, at: 'soon' }", /at takes an instant/],
    ["{ taps: ['scout.at'] }", /taps takes <part>\.out\.<output>/],
    ["{ seconds: 1, state: true, at: 2 }", /at 2 is after the 1 s played/],
    ["{ state: 'nobody' }", /there is no part "nobody"/],
  ]) {
    const out = await t.run(`await wb.run(${options});`);
    assert.match(out, /** @type {RegExp} */ (wanted), String(options));
    assert.doesNotMatch(out, /--(at|tap|for|state)/, String(options));
  }
});

test("a run is cut by the call's own time before the call is given up on", async () => {
  const t = toolOn(await opened(), { timeoutMs: 2000 });
  const out = await t.run("const r = await wb.run({ seconds: 100000 }); return r.played.cut;");
  assert.equal(out, "wall_guard");
});

/** An edit the run cannot take, so the page starts a new one and says so. */
const LAYOUT = `await wb.edit("{ share: 3,", "{ share: 4,")`;

test("the notice of a new run is marked as no fault, in the result and its rows", async () => {
  const b = await opened();
  const t = toolOn(b);
  const out = JSON.parse(await t.run(`return ${LAYOUT};`));
  assert.equal(out.ok, true);
  assert.equal(out.diagnostics.length, 1, "it is still there");
  assert.equal(out.diagnostics[0].notice, true);
  assert.match(out.diagnostics[0].text, /^notice, not a fault: LOAD .*new run/);
  assert.match(b.core.diagnostics()[0].text, /^LOAD /, "the person's list is as it was");

  const rows = await toolOn(await opened()).run(`return wb.text(${LAYOUT});`);
  assert.match(rows, /^notice, not a fault: LOAD /);
  assert.match(rows, /\nthe text is in force, and nothing is listed as wrong \(a notice is not a fault\)\n$/);
});

test("a fault listed beside a notice is not marked", async () => {
  const b = await opened();
  const t = toolOn(b);
  b.core.problem("SOMETHING-WRONG");
  const out = JSON.parse(await t.run(`return ${LAYOUT};`));
  assert.deepEqual(out.diagnostics.map((/** @type {any} */ d) => d.notice ?? false), [false, true]);
  assert.match(out.diagnostics[0].text, /^LOAD SOMETHING-WRONG/);
  const rows = await t.run("return wb.text(await wb.edit('{ share: 4,', '{ share: 5,'));");
  assert.match(rows, /^LOAD SOMETHING-WRONG\n/);
  assert.match(rows, /\nthe text is in force, and what is above and not a notice is listed as wrong\n$/);
});

test("report marks the notice and counts it apart", async () => {
  const t = toolOn(await opened());
  await t.run(`${LAYOUT};`);
  const report = JSON.parse(await t.run("return wb.report();"));
  assert.equal(report.diagnostics[0].notice, true);
  assert.match(await t.run("return wb.text(wb.report());"), /^notice, not a fault: LOAD [\s\S]*\nrunning: 1 listed, 1 of them a notice\n$/);
});

test("an edit that builds and cannot be put in force says so, not that it did not build", async () => {
  const b = await opened();
  /** @type {NonNullable<typeof b.core.run>} */ (b.core.run).install = () => ({ ok: false, reload: false, why: "no", diagnostics: [{ code: "N004", severity: "error", message: "the fuse blew" }] });
  const t = toolOn(b);
  const rows = await t.run('return wb.text(await wb.edit(\'"reach", { value: 6\', \'"reach", { value: 7\'));');
  assert.match(rows, /the fuse blew/);
  assert.match(rows, /\nthe text was not put in force: nothing changed\n$/);
});

test("text prints rows of what wb returned, and nothing else", async () => {
  const b = await opened();
  const t = toolOn(b);
  const refused = await t.run('return wb.text(await wb.edit(".part(log)", ".part(nope)"));');
  assert.match(refused, /workbench\.js:\d+/);
  assert.match(refused, /did not build: nothing changed/);
  assert.match(await t.run('return wb.text(await wb.edit(\'"reach", { value: 6\', \'"reach", { value: 7\'));'), /in force/);
  assert.match(await t.run("return wb.text(wb.report());"), /^running/);
  assert.match(await t.run("return wb.text({ a: 1 });"), /^Error: wb\.text takes a result of wb\./);
});
