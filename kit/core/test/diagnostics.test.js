// The diagnostics a workbench lists (kit/core/diagnostics.js): one shape, named slots in one order, one list, and a
// notice only when the list differs.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createDiagnostics, listedDiagnostic, runDiagnostics, testDiagnostics, SLOTS } from "../diagnostics.js";

const d = (/** @type {string} */ message, source = "host") => listedDiagnostic(source, { code: "LOAD", severity: "error", message });
const messages = (/** @type {Array<{ message: string }>} */ list) => list.map((x) => x.message);

test("one shape: a severity that is not a warning is an error, the printed text is made when none is given, and a loc gives the line", () => {
  assert.deepEqual(listedDiagnostic("host", { code: "LOAD", message: "m" }), { source: "host", code: "LOAD", severity: "error", message: "m", text: "LOAD m" });
  assert.deepEqual(listedDiagnostic("file", { code: "K007", severity: "warning", message: "m", fix: "f", file: "a.js", loc: { start: { line: 3 } } }), { source: "file", code: "K007", severity: "warning", message: "m", fix: "f", file: "a.js", line: 3, text: "K007 m\n  fix: f" });
  assert.deepEqual(listedDiagnostic("run", { code: "N008", severity: "info", message: "m", line: 0, text: "printed" }), { source: "run", code: "N008", severity: "error", message: "m", line: 0, text: "printed" });
});

test("the slots are listed in their one order, whatever order they were written in", () => {
  assert.deepEqual([...SLOTS], ["host", "tests", "load", "halted", "page", "run"]);
  const all = createDiagnostics();
  for (const slot of /** @type {const} */ (["run", "page", "halted", "load", "tests"])) all.replace(slot, [d(slot)]);
  all.report([d("host")]);
  assert.deepEqual(messages(all.list()), [...SLOTS]);
});

test("the host slot is only appended to; every other slot is replaced, alone", () => {
  const all = createDiagnostics();
  all.report([d("a")]);
  all.replace("load", [d("l1"), d("l2")]);
  all.replace("run", [d("r1"), d("r2")]);
  all.report([d("b")]);
  all.replace("load", [d("l3")]);
  assert.deepEqual(messages(all.list()), ["a", "b", "l3", "r1", "r2"]);
  all.replace("run", [d("r1")]);
  all.replace("load", []);
  assert.deepEqual(messages(all.list()), ["a", "b", "r1"]);
});

test("a slot holds what it was given then: a source's list changed later, or the returned list, changes nothing", () => {
  const all = createDiagnostics();
  const reported = [d("a")], load = [d("l")];
  all.report(reported);
  all.replace("load", load);
  reported.push(d("late"));
  load.push(d("late"));
  all.list().push(d("pushed"));
  assert.deepEqual(messages(all.list()), ["a", "l"]);
});

test("a notice comes only from notify, the first time even for an empty list, then only when the printed texts differ", () => {
  const all = createDiagnostics();
  /** @type {string[][]} */
  const told = [];
  all.subscribe((list) => told.push(messages(list)));
  all.notify();
  assert.deepEqual(told, [[]]);
  all.notify();
  all.report([d("a")]);
  all.replace("load", [d("l")]);
  assert.deepEqual(told, [[]], "writing a slot tells nobody");
  all.notify();
  assert.deepEqual(told, [[], ["a", "l"]]);
  all.replace("load", [d("l")]);
  all.notify();
  assert.equal(told.length, 2, "the same texts again");
  all.replace("load", []);
  all.notify();
  assert.deepEqual(told.at(-1), ["a"], "a list that shrank is told");
});

test("every subscriber is told until it unsubscribes, and two lists share nothing", () => {
  const all = createDiagnostics(), other = createDiagnostics();
  let first = 0, second = 0;
  const stop = all.subscribe(() => first++);
  all.subscribe(() => second++);
  all.notify();
  stop();
  all.report([d("a")]);
  all.notify();
  assert.deepEqual([first, second], [1, 2]);
  assert.deepEqual(other.list(), []);
});

test("a run's look: its rows, the page's and why the loop stopped, each printed its own way", () => {
  const status = {
    diagnostics: [{ code: "N001", severity: "error", message: "bad", part: "ball", T: "3/2" }, { code: "N012", severity: "warning", message: "no fit", T: 0 }],
    page: [{ code: "H004", severity: "error", message: "a frame threw", T: 1 }],
    halted: { code: "H004", severity: "error", message: "a frame threw", T: 1 },
  };
  const { halted, page, run } = runDiagnostics(status);
  assert.deepEqual(run.map((x) => [x.source, x.severity, x.text]), [["run", "error", "N001 ball at T=3/2: bad"], ["run", "warning", "N012 at T=0: no fit"]]);
  assert.deepEqual(page.map((x) => [x.source, x.text]), [["page", "H004 a frame threw"]]);
  assert.deepEqual(halted.map((x) => [x.source, x.text]), [["page", "H004 a frame threw (the frame loop stopped: press Resume)"]]);
});

test("no run to look at: those three slots are empty", () => {
  assert.deepEqual(runDiagnostics(undefined), { halted: [], page: [], run: [] });
  assert.deepEqual(runDiagnostics({ diagnostics: [], page: [], halted: null }), { halted: [], page: [], run: [] });
});

test("the package tests' diagnostics, package by package, under `tests`", () => {
  const found = testDiagnostics([{ diagnostics: [{ code: "N001", severity: "error", message: "a" }] }, { diagnostics: [] }, { diagnostics: [{ code: "H017", severity: "warning", message: "b", fix: "f" }] }]);
  assert.deepEqual(found.map((x) => [x.source, x.severity, x.text]), [["tests", "error", "N001 a"], ["tests", "warning", "H017 b\n  fix: f"]]);
});
