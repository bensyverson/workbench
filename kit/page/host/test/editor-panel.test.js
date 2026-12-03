// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// The editor stage's panel (editor-panel.js) and the draft rebase it uses (editor.js's rebaseDraft), over a stand-in
// DOM (reviewer-79, issue APskkG L4 and L5): a draft held while a write-back lands is rebased onto the written text when
// the two edits do not meet, and otherwise kept and said to be under a changed text, never silently reverted; a write
// or a show from an earlier load's holder never reaches the view a later load built.
import { test } from "node:test";
import assert from "node:assert/strict";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { this.children.push(...c); }
  replaceChildren() { this.children = []; }
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { text }) };
const { createEditorPanel } = await import("../editor-panel.js");
const { rebaseDraft } = await import("../../../core/editor.js");

const all = (n) => [n, ...(n.children ?? []).flatMap(all)];

test("rebaseDraft puts a draft's edit onto a written text when the two do not meet, and refuses when they do", () => {
  const base = "a = 1;\nb = 2;\nc = 3;\n";
  assert.deepEqual(rebaseDraft(base, "a = 9;\nb = 2;\nc = 3;\n", "a = 1;\nb = 2;\nc = 7;\n"), { ok: true, text: "a = 9;\nb = 2;\nc = 7;\n" });
  assert.deepEqual(rebaseDraft(base, "a = 1;\nb = 2;\nc = 3;\n// note\n", "a = 4;\nb = 2;\nc = 3;\n"), { ok: true, text: "a = 4;\nb = 2;\nc = 3;\n// note\n" }, "an edit after the write");
  assert.deepEqual(rebaseDraft(base, "a = 1;\nb = 5;\nc = 3;\n", "a = 1;\nb = 6;\nc = 3;\n"), { ok: false }, "both edit b");
  assert.deepEqual(rebaseDraft(base, "a = 1;\nb = 2;\nc = 3 ;\n", "a = 1;\nb = 2;\nc = 33;\n"), { ok: false }, "edits that touch conflict");
  assert.deepEqual(rebaseDraft(base, base, "x"), { ok: true, text: "x" }, "no draft: the written text");
  assert.deepEqual(rebaseDraft(base, "y", base), { ok: true, text: "y" }, "no write: the draft");
});

/** The panel over a stand-in Core: a workbench's text, which the test writes, and the writes asked of it. */
function panel() {
  const box = new FakeNode("div");
  const asked = [];
  const core = {
    opened: 0, loaded: null, text: null, canUndo: false, canRedo: false, packageFiles: () => [],
    apply: (draft) => { asked.push(draft); return Promise.resolve({ ok: true }); },
    undo: () => Promise.resolve({ ok: true }), redo: () => Promise.resolve({ ok: true }),
    /** Another workbench, with this text, or with none to edit. */
    open(text, source = text ?? "") { Object.assign(core, { opened: core.opened + 1, loaded: { source, sourceName: "x.js" }, text, canUndo: false }); },
  };
  const p = createEditorPanel({ box: () => box, core });
  const open = (text, source) => { core.open(text, source); p.build(); };
  /** A write the Core made: its text moves, and the panel is told. */
  const written = (text) => { Object.assign(core, { text, canUndo: true }); p.show(); };
  const area = () => all(box).find((n) => n.tag === "textarea");
  const button = (label) => all(box).find((n) => n.tag === "button" && n.children[0].text === label);
  const note = () => all(box).find((n) => n.tag === "span" && n.attrs.class === "dim");
  return { p, box, core, asked, open, written, area, button, note };
}
const tick = () => new Promise((r) => setTimeout(r, 0));

test("a draft held while a write-back lands is rebased onto the written text", () => {
  const t = panel();
  t.open("a = 1;\nb = 2;\n");
  const area = t.area();
  assert.equal(area.value, "a = 1;\nb = 2;\n");
  area.value = "a = 9;\nb = 2;\n";
  area.oninput();
  // a Grip's release wrote b
  t.written("a = 1;\nb = 5;\n");
  assert.equal(area.value, "a = 9;\nb = 5;\n", "the draft keeps its edit and gains the write");
  assert.match(t.note().textContent, /edited/);
  assert.doesNotMatch(t.note().textContent, /changed under/);
});

test("a draft whose edit meets the write is kept, and the panel says the text changed under it", () => {
  const t = panel();
  t.open("a = 1;\nb = 2;\n");
  const area = t.area();
  area.value = "a = 1;\nb = 7;\n";
  area.oninput();
  t.written("a = 1;\nb = 5;\n");
  assert.equal(area.value, "a = 1;\nb = 7;\n", "the draft is not reverted");
  assert.match(t.note().textContent, /changed under/);
  // the person's own Apply, Undo or Redo shows the text
  t.p.show(true);
  assert.equal(area.value, "a = 1;\nb = 5;\n");
  assert.doesNotMatch(t.note().textContent, /changed under/);
});

test("Apply asks the Core to apply the draft, and then shows the text the Core holds", async () => {
  const t = panel();
  t.open("a = 1;\n");
  t.area().value = "a = broken\n";
  t.button("Apply").onclick();
  assert.deepEqual(t.asked, ["a = broken\n"]);
  await tick();
  assert.equal(t.area().value, "a = 1;\n");
  assert.equal(t.button("Undo").disabled, true);
});

test("a workbench with no text to edit shows its source, and no buttons", () => {
  const t = panel();
  t.open(null, "// nothing built\n");
  assert.equal(t.area(), undefined);
  assert.equal(t.button("Apply"), undefined);
  t.p.show();
});

test("an Apply that ends after another workbench is opened does not touch its view", async () => {
  const t = panel();
  t.open("old = 1;\n");
  t.button("Apply").onclick();
  t.open("fresh = 1;\n");
  const area = t.area();
  area.value = "fresh = 2;\n";
  await tick();
  assert.equal(area.value, "fresh = 2;\n", "the draft of the new view stays");
  // nor does a show before the panel is built for the workbench now open
  t.core.open("third = 1;\n");
  t.p.show(true);
  assert.equal(t.area().value, "fresh = 2;\n");
});

// The timeline holds the Program (2026-12-02): "an unapplied draft survives a scrub", rebased where the changes do not
// meet, else kept with a note that the text under it changed, and never overwritten by a scrub.
test("a draft survives moves along the timeline: rebased onto each text, and back on its own text as it was typed", () => {
  const t = panel();
  t.open("a = 1;\nb = 2;\nc = 2222;\n");
  const area = t.area();
  const draft = "a = 9;\nb = 2;\nc = 2222;\n";
  area.value = draft;
  area.oninput();
  const moves = ["a = 1;\nb = 2;\nc = 22;\n", "a = 1;\nb = 2;\nc = 2;\n", "a = 1;\nb = 2;\nc = 2222;\n"];
  const read = moves.map((text) => { t.written(text); assert.doesNotMatch(t.note().textContent, /changed under/); return area.value; });
  assert.deepEqual(read, ["a = 9;\nb = 2;\nc = 22;\n", "a = 9;\nb = 2;\nc = 2;\n", draft]);
  t.written(moves[1]);
  assert.equal(area.value, read[1]);
});

test("a draft that a moment's text meets is kept with a note, and the note goes when the timeline is back", () => {
  const t = panel();
  t.open("a = 1;\nb = 2;\n");
  const area = t.area();
  area.value = "a = 1;\nb = 7;\n";
  area.oninput();
  t.written("a = 1;\nb = 5;\n");
  assert.equal(area.value, "a = 1;\nb = 7;\n");
  assert.match(t.note().textContent, /changed under/);
  t.written("a = 1;\nb = 2;\n");
  assert.equal(area.value, "a = 1;\nb = 7;\n");
  assert.doesNotMatch(t.note().textContent, /changed under/);
});

// A write waiting for its build when the timeline moves keeps nothing (`stale`), so the textarea has nothing of it to
// show in the draft's place: the draft is the person's only copy.
for (const [label, ask] of [["Apply", "apply"], ["Undo", "undo"], ["Redo", "redo"]]) {
  test(`a draft survives a write by ${label} that kept nothing because the timeline moved while it was waiting`, async () => {
    const t = panel();
    t.open("a = 1;\nb = 2;\n");
    const area = t.area();
    area.value = "a = 1;\nb = 7;\n";
    area.oninput();
    let end;
    t.core[ask] = () => new Promise((r) => { end = r; });
    t.button(label).onclick();
    t.written("a = 1;\nb = 5;\n");
    end({ ok: false, stale: true, diagnostics: [] });
    await tick();
    assert.equal(area.value, "a = 1;\nb = 7;\n", "never overwritten");
    assert.match(t.note().textContent, /changed under/);
  });
}

test("a draft that a move makes equal to the text shown is still the person's draft when the timeline moves on", () => {
  const t = panel();
  t.open("a = 1;\n\nb = 2;\n");
  const area = t.area();
  area.value = "a = 9;\n\nb = 2;\n";
  area.oninput();
  t.written("a = 9;\n\nb = 2;\n");
  assert.equal(area.value, "a = 9;\n\nb = 2;\n");
  t.written("a = 1;\n\nb = 2;\n");
  assert.equal(area.value, "a = 9;\n\nb = 2;\n", "never overwritten");
});
