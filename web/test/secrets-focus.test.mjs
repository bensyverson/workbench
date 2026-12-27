// The key's dialog and what is around it (bench/HOST.md `[host.page-fetch]`): where the focus is while it is up and
// once it goes, and what a press or an Escape meant for the page beneath does to it or through it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { installViewDom } from "./view-dom.mjs";
import { OP, EVENT } from "../abi.js";
import { createDom } from "../dom.js";
import { createSecrets } from "../secrets.js";

const KEY = "k3y-V4LUE-0123456789";
const ASK = Object.freeze({ file: "app.bench", origin: "https://a.example", secret: "a_key" });
const settle = () => new Promise((r) => setImmediate(r));

function rig() {
  const { doc, root } = installViewDom();
  doc.body = doc.createElement("body");
  doc.body.appendChild(root);
  const clock = { t: 1000 };
  const secrets = createSecrets({ document: /** @type {any} */ (doc), now: () => clock.t });
  const got = { events: [], views: [] };
  const dom = createDom(root, {
    event: (node, kind) => got.events.push([node, kind]),
    mountEditor() {},
    view: (bytes) => got.views.push(bytes),
    raised: (el, show) => secrets.raise(el, show),
    sealed: (ev) => secrets.holds(ev),
  });
  const dialog = () => doc.body.childNodes.find((n) => n.localName === "dialog");
  const field = () => dialog().childNodes.find((n) => n.localName === "input");
  const button = (label) => dialog().childNodes.flatMap((n) => n.childNodes).find((b) => b.textContent === label);
  const fire = (el, kind, e = {}) => {
    for (const l of [...(el.listeners[kind] || [])]) l.f({ type: kind, target: el, preventDefault() {}, ...e });
  };
  /** The person waits out the first half second and presses the button `label`. */
  const press = (label, value) => {
    clock.t += 600;
    if (value !== undefined) field().value = value;
    fire(button(label), "click");
  };
  const textarea = () => {
    const el = doc.createElement("textarea");
    doc.body.appendChild(el);
    el.focus();
    return el;
  };
  return { doc, root, dom, clock, secrets, got, dialog, field, button, fire, press, textarea };
}

/** A frame's patches, from ops whose strings are written out. @param {any[][]} ops */
function frame(ops) {
  let blob = "";
  const words = [];
  for (const [op, ...args] of ops) {
    words.push(op);
    for (const a of args) {
      if (typeof a === "string") {
        words.push(blob.length, a.length);
        blob += a;
      } else words.push(a);
    }
  }
  return /** @type {any} */ ({ patches: Uint32Array.from(words), str: (o, n) => blob.slice(o, o + n) });
}

const HOST = 5;
const BOX = 6;
const heldWrite = () => frame([
  [OP.CREATE, HOST, 0, 0, "div"],
  [OP.ATTR, HOST, "class", "wb-held"],
  [OP.CREATE, BOX, HOST, 0, "dialog"],
  [OP.ATTR, BOX, "data-wb-shown", "1"],
]);
const held = (s) => s.root.childNodes[0].childNodes[0];

test("a held write opened while the key is typed leaves the focus in the field", () => {
  const s = rig();
  void s.secrets.ask(ASK);
  const field = s.field();
  field.focus();
  s.dom.apply(heldWrite());
  assert.equal(held(s).open, true, "the held dialog opened");
  assert.equal(s.doc.activeElement, field);
  // and a browser's own second showing of it, after it was closed under the key's dialog
  held(s).open = false;
  s.fire(held(s), "close");
  assert.equal(s.doc.activeElement, field);
});

test("a held write opened before the key is typed leaves the key's dialog the focus", () => {
  const s = rig();
  void s.secrets.ask(ASK);
  s.dom.apply(heldWrite());
  assert.equal(s.doc.activeElement, s.dialog());
});

test("Escape and the browser's cancel do not decline the key in the first half second, and do after it", async () => {
  for (const kind of ["keydown", "cancel"]) {
    const s = rig();
    const got = [];
    void s.secrets.ask(ASK).then((h) => got.push(h));
    s.clock.t += 499;
    s.fire(s.dialog(), kind, { key: "Escape" });
    await settle();
    assert.deepEqual(got, [], kind);
    s.clock.t += 1;
    s.fire(s.dialog(), kind, { key: "Escape" });
    await settle();
    assert.deepEqual(got, [false], kind);
  }
});

test("a dialog the browser closes by itself in the first half second is shown again, with what was typed", async () => {
  const s = rig();
  const got = [];
  void s.secrets.ask(ASK).then((h) => got.push(h));
  const box = s.dialog();
  s.field().value = "half";
  box.open = false;
  s.fire(box, "close");
  await settle();
  assert.deepEqual(got, []);
  assert.equal(s.dialog(), box);
  assert.equal(box.open, true);
  assert.equal(s.field().value, "half");
  s.clock.t += 600;
  s.fire(box, "close");
  await settle();
  assert.deepEqual(got, [false]);
});

test("the focus goes back where it was when the dialog goes, however it goes", () => {
  for (const [how, go] of Object.entries({
    escape: (s) => s.fire(s.dialog(), "keydown", { key: "Escape" }),
    use: (s) => s.press("Use this key", KEY),
    notNow: (s) => s.press("Not now"),
    forgotten: (s) => s.secrets.forget(ASK.file),
  })) {
    const s = rig();
    const editor = s.textarea();
    void s.secrets.ask(ASK);
    s.clock.t += 600;
    go(s);
    assert.equal(s.doc.activeElement, editor, how);
  }
});

test("with several keys asked in turn, the focus goes back once, after the last", () => {
  const s = rig();
  const editor = s.textarea();
  void s.secrets.ask(ASK);
  void s.secrets.ask({ ...ASK, secret: "b_key" });
  s.press("Not now");
  assert.equal(s.doc.activeElement, s.dialog());
  s.press("Not now");
  assert.equal(s.doc.activeElement, editor);
  // and the next question starts over
  const other = s.textarea();
  void s.secrets.ask({ ...ASK, secret: "c_key" });
  s.press("Not now");
  assert.equal(s.doc.activeElement, other);
});

test("the focus goes to a held write's dialog that opened meanwhile", () => {
  const s = rig();
  s.textarea();
  void s.secrets.ask(ASK);
  s.dom.apply(heldWrite());
  s.press("Not now");
  assert.equal(s.doc.activeElement, held(s));
});

test("where what had the focus is gone, the focus is left to the page", () => {
  const s = rig();
  const editor = s.textarea();
  void s.secrets.ask(ASK);
  let focused = 0;
  editor.focus = () => focused++;
  editor.remove();
  s.press("Not now");
  assert.equal(focused, 0);
});

test("a press that begins just after the dialog has gone presses nothing beneath, and a release still lets go", () => {
  const s = rig();
  s.dom.apply(frame([
    [OP.CREATE, 8, 0, 0, "div"], [OP.LISTEN, 8, EVENT.POINTER_DOWN], [OP.LISTEN, 8, EVENT.POINTER_UP], [OP.LISTEN, 8, EVENT.POINTER_CANCEL],
    [OP.CREATE, 9, 0, 0, "button"], [OP.LISTEN, 9, EVENT.CLICK], [OP.LISTEN, 9, EVENT.ACTIVATE],
  ]));
  const [pad, button] = s.root.childNodes;
  let captured = 0;
  pad.setPointerCapture = () => captured++;
  void s.secrets.ask(ASK);
  s.press("Use this key", KEY);
  pad.dispatch("pointerdown", { pointerId: 1 });
  button.dispatch("click", { pointerId: 1 });
  assert.deepEqual([s.got.views.length, s.got.events.length, captured], [0, 0, 0]);
  pad.dispatch("pointerup", { pointerId: 1 });
  pad.dispatch("pointercancel", { pointerId: 1 });
  assert.equal(s.got.views.length, 2, "a release and a cancel are never held back");
  // the press that began then is held back to its click, however late that comes
  s.clock.t += 600;
  button.dispatch("click", { pointerId: 1 });
  assert.deepEqual([s.got.views.length, s.got.events.length], [2, 0]);
  // and the next press is the page's
  pad.dispatch("pointerdown", { pointerId: 1 });
  button.dispatch("click", { pointerId: 1 });
  assert.equal(s.got.views.length, 4);
  assert.equal(s.got.events.length, 1);
});
