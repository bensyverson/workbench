// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// The host's diagnostics panel (diagnostics-panel.js), over a stand-in DOM: it draws kit/core's one list, filled from
// what the host holds at each look.
import { test } from "node:test";
import assert from "node:assert/strict";
import { listedDiagnostic } from "../../../core/diagnostics.js";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.textContent = ""; this.className = ""; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { this.children.push(...c); }
  replaceChildren() { this.children = []; }
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { textContent: text }) };
const { createDiagnosticsPanel } = await import("../diagnostics-panel.js");

const d = (source, message, severity = "error") => listedDiagnostic(source, { code: "LOAD", severity, message });

/** A panel over what a host holds: the load's list, the package tests' results and the run's status, each changeable. */
function host() {
  const els = { diag: new FakeNode("div"), "diag-count": new FakeNode("span") };
  const held = { load: undefined, tests: [], status: undefined };
  const panel = createDiagnosticsPanel({
    $: (id) => { assert.ok(Object.hasOwn(els, id), `the page has #${id}`); return els[id]; },
    load: () => held.load,
    tests: () => held.tests,
    status: () => held.status,
  });
  const rows = (n) => (n.tag === "pre" ? [n.children[0].textContent] : n.children.flatMap(rows));
  const groups = (n) => (n.tag === "h4" ? [n.children[0].textContent] : n.children.flatMap(groups));
  return { els, held, panel, rows: () => rows(els.diag), groups: () => groups(els.diag), count: () => els["diag-count"].textContent, tag: () => els["diag-count"].className };
}

test("nothing to list: the first show says so, and draws nothing before it", () => {
  const h = host();
  assert.deepEqual(h.els.diag.children, []);
  h.panel.show();
  assert.equal(h.els.diag.children[0].children[0].textContent, "No diagnostics.");
  assert.deepEqual([h.count(), h.tag()], ["0", "tag"]);
});

test("all six sources are one list, in the slots' order, with the count tagged bad when any is an error", () => {
  const h = host();
  h.panel.report([d("host", "reported")]);
  h.held.tests = [{ diagnostics: [{ code: "N001", severity: "error", message: "a test's" }] }];
  h.held.load = [d("package pins", "the load's")];
  h.held.status = { diagnostics: [{ code: "N012", severity: "warning", message: "no fit", part: "ball", T: 2 }], page: [{ code: "H013", severity: "warning", message: "the page's" }], halted: { code: "H004", severity: "error", message: "threw" } };
  h.panel.show();
  assert.deepEqual(h.rows(), ["LOAD reported", "N001 a test's", "LOAD the load's", "H004 threw (the frame loop stopped: press Resume)", "H013 the page's", "N012 ball at T=2: no fit"]);
  assert.deepEqual(h.groups(), ["host", "tests", "package pins", "page", "run"]);
  assert.deepEqual([h.count(), h.tag()], ["6", "tag bad"]);
});

test("a report waits for the next show, and stays over every later load", () => {
  const h = host();
  h.held.load = [d("file", "first load's", "warning")];
  h.panel.show();
  h.panel.report([d("host", "reported")]);
  assert.deepEqual(h.rows(), ["LOAD first load's"]);
  h.panel.show();
  h.held.load = [d("file", "second load's", "warning")];
  h.panel.show();
  assert.deepEqual(h.rows(), ["LOAD reported", "LOAD second load's"]);
  h.held.load = undefined;
  h.panel.show();
  assert.deepEqual(h.rows(), ["LOAD reported"]);
});

test("each show reads again: a load's list changed in place, emptied test results, a run's list a rewind shrank", () => {
  const h = host();
  const row = (message, T) => ({ code: "N001", severity: "warning", message, T });
  h.held.load = [d("package pins", "old", "warning")];
  h.held.tests = [{ diagnostics: [row("t")] }];
  const run = [row("a", 1), row("b", 2)];
  h.held.status = { diagnostics: run, page: [], halted: null };
  h.panel.show();
  assert.equal(h.count(), "4");
  h.held.load = [d("package pins", "new", "warning")];
  h.held.tests = [];
  run.length = 1;
  h.panel.show();
  assert.deepEqual(h.rows(), ["LOAD new", "N001 at T=1: a"]);
  assert.deepEqual([h.count(), h.tag()], ["2", "tag"]);
});

test("a show given a snapshot's status reads that one in place of the run's", () => {
  const h = host();
  h.held.status = { diagnostics: [], page: [{ code: "H001", severity: "warning", message: "now" }], halted: null };
  h.panel.show({ diagnostics: [], page: [{ code: "H002", severity: "warning", message: "the snapshot's" }], halted: null });
  assert.deepEqual(h.rows(), ["H002 the snapshot's"]);
});

test("the panel is drawn again only when the texts differ", () => {
  const h = host();
  h.held.load = [d("file", "one")];
  h.panel.show();
  const drawn = h.els.diag.children[0];
  h.held.load = [d("file", "one")];
  h.panel.show();
  assert.equal(h.els.diag.children[0], drawn);
  h.held.load = [d("file", "two")];
  h.panel.show();
  assert.notEqual(h.els.diag.children[0], drawn);
});
