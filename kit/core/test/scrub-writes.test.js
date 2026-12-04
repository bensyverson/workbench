// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// A scrub and the writes around it (project/2026-12-02-timeline-holds-the-program-design.md, "Writes and a scrub"):
// a scrub drops every write asked for before it and not yet in force, whether or not it crosses a text edit; first it
// takes out the previews no write has taken; the dropped write is listed; and afterward the records, the params, the
// text and `textInForce()` agree, with no later history discarded by a late write. And an Apply that does not build
// keeps the person's draft. On the lens bench, the gallery's Grotesk and the editor itself; none a founding one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createCore } from "../core.js";
import { createEditor } from "../editor.js";
import { replayBuild } from "../load.js";
import { createSession } from "../../page/host/session.js";
import { frames } from "../../page/fixtures/bench.js";
import { replay } from "../../run/index.js";
import { env, lensPackage, ROOT } from "../../page/host/test/examples-fixture.js";
import { readPackageDir } from "../../../scripts/pkg/dir.js";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { this.children.push(...c); }
  replaceChildren() { this.children = []; }
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { text }) };
const { createEditorPanel } = await import("../../page/host/editor-panel.js");

function desk(loading = env) {
  const f = frames();
  const core = createCore({ env: loading, requestFrame: f.requestFrame, createSession });
  let ms = 0;
  const play = (n = 10) => { for (let i = 0; i < n; i++) f.tick(ms += 16); };
  return { core, play };
}
const until = async (done, said) => {
  for (let i = 0; i < 1000 && !done(); i++) await new Promise((r) => setTimeout(r, 2));
  assert.ok(done(), said);
};
const run = (d) => d.core.run.page.run;
const dropped = (d) => d.core.diagnostics().filter((x) => x.source === "editor" && /the timeline moved before/.test(x.message));
/** Waits for the Core to list `n` dropped writes. */
const drops = (d, n) => until(() => dropped(d).length >= n, JSON.stringify(d.core.diagnostics().map((x) => x.text)));
async function replays(d, initial, loading = env) {
  const record = JSON.parse(JSON.stringify(run(d).record()));
  const build = await replayBuild(initial, record.log, loading);
  const r = replay(initial.composed, { runtimes: initial.runtimes, packages: initial.packages.map((p) => p.loaded), ...(build ? { build } : {}) }, record);
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
}

async function lens() {
  const d = desk();
  d.core.add({ packages: { lens: lensPackage() } });
  await d.core.openPreset("lens", "examples/bench.js");
  d.play(2);
  return { ...d, initial: d.core.loaded };
}
const radius = (d) => d.core.run.recordOf("bench").lens[0].radius;
const grip = (d, at, phase) => assert.deepEqual(d.core.run.viewEvent("bench", "wb-grip", { grip: "radius", index: 0, at, phase }, "bench"), []);
const dragOut = (d) => { grip(d, [42, 40], "preview"); grip(d, [47, 40], "preview"); d.play(2); };
const moveSecond = (t) => t.replace("at: [65, 60]", "at: [70, 55]");
const wider = (t) => t.replace("radius: 20", "radius: 33");
/** The lens bench played, with an edit applied midway: `before` is a moment before it. */
async function edited() {
  const d = await lens();
  d.play();
  d.core.run.pause();
  const before = run(d).seconds;
  const first = d.core.text;
  d.core.run.resume();
  d.play(2);
  assert.equal((await d.core.apply(moveSecond(d.core.text))).ok, true);
  d.play(10);
  return { ...d, before, first, second: d.core.text };
}
/** The records, the text and `textInForce` agree at the head, and stay so on Resume. */
async function agrees(d, want) {
  assert.deepEqual([radius(d), d.core.text, d.core.run.textInForce()], [12, want, true]);
  d.core.run.resume();
  d.play(20);
  assert.deepEqual([radius(d), d.core.text, d.core.run.textInForce()], [12, want, true]);
  await replays(d, d.initial);
}

test("a Grip release still building when a scrub crosses a text edit is dropped and listed, and its preview taken out", async () => {
  const d = await edited();
  dragOut(d);
  grip(d, [47, 40], "commit");
  d.core.run.scrub(d.before);
  assert.equal(d.core.text, d.first);
  await drops(d, 1);
  assert.equal(dropped(d)[0].severity, "warning");
  assert.match(dropped(d)[0].message, /radius/);
  d.core.run.scrub(d.core.run.snapshot().head);
  await agrees(d, d.second);
});

test("a Grip release still building when a scrub crosses no text edit is dropped, and discards no later history", async () => {
  const d = await lens();
  d.play(20);
  const text = d.core.text;
  dragOut(d);
  const head = d.core.run.snapshot().head;
  grip(d, [47, 40], "commit");
  d.core.run.scrub(head - 0.1);
  const T = run(d).seconds;
  const top = d.core.run.snapshot().head;
  assert.ok(top >= head);
  await drops(d, 1);
  assert.deepEqual([run(d).seconds, d.core.run.snapshot().head, d.core.text, d.core.canUndo], [T, top, text, false]);
  d.core.run.scrub(top);
  await agrees(d, text);
});

test("an Apply and an Undo still building when a scrub crosses no text edit are dropped and listed", async () => {
  const d = await edited();
  const head = d.core.run.snapshot().head;
  const apply = d.core.apply(wider(d.core.text));
  d.core.run.scrub(head - 0.05);
  const r = await apply;
  assert.deepEqual([r.ok, r.stale, d.core.text], [false, true, d.second]);
  assert.equal(dropped(d).length, 1);
  assert.match(dropped(d)[0].message, /Apply/);
  const undo = d.core.undo();
  d.core.run.scrub(head - 0.06);
  assert.equal((await undo).stale, true);
  assert.equal(dropped(d).length, 2);
  assert.match(dropped(d)[1].message, /Undo/);
  assert.ok(run(d).later);
  // a write asked for after the scrub is not the scrub's to drop
  assert.equal((await d.core.apply(wider(d.core.text))).ok, true);
  assert.equal(dropped(d).length, 2);
});

test("an Apply still building when Resume plays the timeline to another text is dropped and listed", async () => {
  const d = await edited();
  d.core.run.scrub(d.before);
  d.core.run.resume();
  const apply = d.core.apply(wider(d.core.text));
  d.play(40);
  assert.equal((await apply).stale, true);
  assert.equal(d.core.text, d.second);
  assert.equal(dropped(d).length, 1);
});

test("a held wb-edit preview never released is taken out by a scrub", async () => {
  const d = await edited();
  assert.deepEqual(d.core.run.viewEvent("bench", "wb-edit", { to: "arg.bench.lens#0:0.radius", value: 18, phase: "preview" }, "bench"), []);
  d.play(3);
  assert.equal(radius(d), 18);
  d.core.run.scrub(d.before);
  d.core.run.scrub(d.core.run.snapshot().head);
  await agrees(d, d.second);
  assert.equal(dropped(d).length, 0, "nothing was asked to be written");
});

test("a write that failed for another reason after a scrub is still dropped, so nothing is put back at a past moment", async () => {
  let end;
  const editor = createEditor({
    text: "a", textFile: null, recordOf: () => ({}),
    rebuild: () => new Promise((r) => { end = r; }),
  });
  const waiting = editor.apply("b");
  await until(() => end, "the build began");
  editor.abandon();
  end({ ok: false, diagnostics: [{ code: "LOAD", severity: "error", message: "no" }] });
  const r = await waiting;
  assert.deepEqual([r.ok, r.stale, editor.text], [false, true, "a"]);
});

// ---- Grotesk: a param's slider ----

const GALLERY = `${ROOT}examples/gallery`;
const unchecked = { ...env, renderCheck: async () => [] };
/** On a display clock: the gallery's Grotesk declares "none" (no timeline), and these tests are of scrubbing a face. */
async function grotesk() {
  const d = desk(unchecked);
  d.core.add({ packages: { grotesk: readPackageDir(`${GALLERY}/grotesk/grotesk`) }, glue: { path: "workbench.js", text: readFileSync(`${GALLERY}/grotesk/workbench.js`, "utf8").replace('.clock("none")', '.clock("display")') } });
  await d.core.open();
  d.play(3);
  return { ...d, initial: d.core.loaded };
}
const slide = (d, value, phase) => assert.deepEqual(d.core.run.viewEvent("regular", "wb-param", { param: "width", value, phase }, "panel"), []);
const release = (d, value) => { slide(d, value, "preview"); d.play(1); slide(d, value, "commit"); };
const width = (d) => run(d).params("regular").width;
const written = (d) => Number(/\.param\("width", \{ value: ([\d.]+),/.exec(d.core.text)[1]);
const face = (d) => [width(d), written(d), d.core.run.textInForce()];
const mark = (d) => { d.core.run.pause(); const T = run(d).seconds; d.core.run.resume(); d.play(2); return T; };

test("Grotesk: a slider release still building when a scrub crosses a text edit leaves the width the text declares", async () => {
  const d = await grotesk();
  const before = mark(d);
  assert.equal((await d.core.apply(`${d.core.text}\n// a note`)).ok, true);
  d.play(5);
  release(d, 1.3);
  d.core.run.scrub(before);
  await drops(d, 1);
  d.core.run.scrub(d.core.run.snapshot().head);
  assert.deepEqual(face(d), [1, 1, true]);
  d.core.run.resume();
  d.play(10);
  assert.deepEqual(face(d), [1, 1, true]);
  await replays(d, d.initial, unchecked);
});

test("Grotesk: two releases still building are both dropped, and the width goes back to before the first", async () => {
  const d = await grotesk();
  const before = mark(d);
  d.play(3);
  release(d, 1.2);
  release(d, 1.3);
  d.core.run.scrub(before);
  await drops(d, 2);
  d.core.run.scrub(d.core.run.snapshot().head);
  assert.deepEqual(face(d), [1, 1, true]);
});

test("Grotesk: a release that landed stays, and a scrub takes out only the one still building", async () => {
  const d = await grotesk();
  release(d, 1.2);
  await until(() => written(d) === 1.2, "the first release");
  d.play(3);
  const before = mark(d);
  release(d, 1.4);
  d.core.run.scrub(before);
  await drops(d, 1);
  d.core.run.scrub(d.core.run.snapshot().head);
  assert.deepEqual(face(d), [1.2, 1.2, true]);
});

test("Grotesk: a scrub after a release landed takes nothing out and logs nothing", async () => {
  const d = await grotesk();
  const before = mark(d);
  release(d, 1.2);
  await until(() => written(d) === 1.2, "the release");
  d.play(3);
  d.core.run.pause();
  const head = d.core.run.snapshot().head;
  const log = JSON.stringify(run(d).record().log);
  d.core.run.scrub(before);
  d.core.run.scrub(head);
  assert.equal(JSON.stringify(run(d).record().log), log);
  assert.deepEqual(face(d), [1.2, 1.2, true]);
  assert.equal(dropped(d).length, 0);
});

test("Grotesk: a held slider preview goes back, on a scrub, to the value a param field had set", async () => {
  const d = await grotesk();
  assert.deepEqual(d.core.run.setParam("regular", "width", 1.1), []);
  d.play(3);
  const before = mark(d);
  slide(d, 1.4, "preview");
  d.play(3);
  d.core.run.scrub(before);
  d.core.run.scrub(d.core.run.snapshot().head);
  assert.equal(width(d), 1.1);
});

test("Grotesk: a value the param field sets over a held preview is a set value, which a scrub leaves", async () => {
  const d = await grotesk();
  slide(d, 1.4, "preview");
  assert.deepEqual(d.core.run.setParam("regular", "width", 1.1), []);
  d.play(3);
  d.core.run.scrub(0.016);
  d.core.run.scrub(d.core.run.snapshot().head);
  assert.equal(width(d), 1.1);
});

test("Grotesk: a held preview that an Apply's new declaration replaced is not what a later one goes back to", async () => {
  const d = await grotesk();
  slide(d, 1.4, "preview");
  d.play(3);
  const redeclared = d.core.text.replace('.param("width", { value: 1,', '.param("width", { value: 0.9,');
  assert.notEqual(redeclared, d.core.text);
  assert.equal((await d.core.apply(redeclared)).ok, true);
  assert.equal(width(d), 0.9);
  d.play(3);
  slide(d, 1.2, "preview");
  d.play(3);
  d.core.run.scrub(0.016);
  d.core.run.scrub(d.core.run.snapshot().head);
  assert.deepEqual(face(d), [0.9, 0.9, true]);
});

test("Grotesk: a dropped release that ends late does not let go of a drag of the same value begun since", async () => {
  const d = await grotesk();
  d.play(3);
  release(d, 1.3);
  d.core.run.scrub(d.core.run.snapshot().head);
  assert.equal(width(d), 1);
  slide(d, 1.3, "preview");
  await drops(d, 1);
  await new Promise((r) => setTimeout(r, 20));
  d.core.run.scrub(0.016);
  d.core.run.scrub(d.core.run.snapshot().head);
  assert.deepEqual(face(d), [1, 1, true]);
});

test("a Grip dragged again while its release is still building: a scrub takes both out", async () => {
  const d = await edited();
  dragOut(d);
  grip(d, [47, 40], "commit");
  grip(d, [47, 40], "preview");
  grip(d, [49, 40], "preview");
  d.play(2);
  d.core.run.scrub(d.before);
  await drops(d, 1);
  d.core.run.scrub(d.core.run.snapshot().head);
  await agrees(d, d.second);
});

test("Grotesk: an Apply that declares the value a held preview shows is not what a scrub takes out", async () => {
  const d = await grotesk();
  slide(d, 1.4, "preview");
  d.play(2);
  assert.equal((await d.core.apply(d.core.text.replace('.param("width", { value: 1,', '.param("width", { value: 1.4,'))).ok, true);
  d.play(2);
  d.core.run.scrub(0.016);
  d.core.run.scrub(d.core.run.snapshot().head);
  assert.deepEqual(face(d), [1.4, 1.4, true]);
});

test("Grotesk: a preview after that Apply goes back to the value the Apply declared", async () => {
  const d = await grotesk();
  slide(d, 1.4, "preview");
  d.play(2);
  assert.equal((await d.core.apply(d.core.text.replace('.param("width", { value: 1,', '.param("width", { value: 1.4,'))).ok, true);
  d.play(2);
  slide(d, 1.2, "preview");
  d.play(2);
  d.core.run.scrub(d.core.run.snapshot().head);
  assert.deepEqual(face(d), [1.4, 1.4, true]);
});

// ---- the draft ----

function panelOn(d) {
  const box = new FakeNode("div");
  const p = createEditorPanel({ box: () => box, core: d.core });
  d.core.subscribe((c) => { if (c === "text") p.show(); });
  p.build();
  const all = (n) => [n, ...(n.children ?? []).flatMap(all)];
  const area = () => all(box).find((n) => n.tag === "textarea");
  const press = async (label) => { all(box).find((n) => n.tag === "button" && n.children[0].text === label).onclick(); await new Promise((r) => setTimeout(r, 0)); };
  const type = (text) => { area().value = text; area().oninput(); };
  return { area, press, type };
}

test("an Apply that does not build keeps the person's draft and lists the refusal; one that builds shows the text", async () => {
  const d = await lens();
  const t = panelOn(d);
  const text = d.core.text;
  const broken = `${text}\nnot javascript (`;
  t.type(broken);
  await t.press("Apply");
  await until(() => d.core.diagnostics().some((x) => x.source === "editor"), "the refusal is listed");
  await new Promise((r) => setTimeout(r, 20));
  assert.deepEqual([t.area().value, d.core.text], [broken, text]);
  t.type(wider(text));
  await t.press("Apply");
  await until(() => d.core.text === wider(text), "the Apply");
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(t.area().value, d.core.text);
});

test("an Apply dropped by a scrub keeps the draft in the editor", async () => {
  const d = await edited();
  const t = panelOn(d);
  const draft = wider(d.core.text);
  t.type(draft);
  const pressed = t.press("Apply");
  d.core.run.scrub(d.core.run.snapshot().head - 0.05);
  await pressed;
  await drops(d, 1);
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(t.area().value, draft);
});
