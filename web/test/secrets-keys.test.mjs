// No key pressed in a key's dialog reaches the core or the run (bench/HOST.md `[host.page-fetch]`): web/dom.js listens
// on the document while a key is still on its way down, so it asks before it acts.
import { test } from "node:test";
import assert from "node:assert/strict";
import { EVENT, EVENT_WORDS, MESSAGE_KIND, OP, VERSION, VIEW_NODE_BASE } from "../abi.js";
import { INSTANCE, createDom } from "../dom.js";
import { createSecrets } from "../secrets.js";
import { installViewDom } from "./view-dom.mjs";

const KEY = "k3y-V4LUE-0123456789";

/** A key table with an entry for each of `codes`, for every modifier. */
function keyTable(codes) {
  const enc = new TextEncoder();
  const parts = [];
  const word = (n) => { const b = new Uint8Array(4); new DataView(b.buffer).setUint32(0, n, true); parts.push(b); };
  const str = (s) => { const b = enc.encode(s); word(b.length); parts.push(b); };
  word(VERSION);
  word(MESSAGE_KIND.KEYS);
  word(codes.length);
  for (const code of codes) { str(code); str(""); word(0); }
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) { out.set(p, at); at += p.length; }
  return out;
}

const kindOf = (bytes) => new Uint32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4)[EVENT_WORDS.KIND];

function rig() {
  const { doc, root } = installViewDom();
  doc.body = doc.createElement("body");
  doc.body.appendChild(root);
  const clock = { t: 0 };
  const secrets = createSecrets({ document: /** @type {any} */ (doc), now: () => clock.t });
  const sent = [];
  const views = [];
  const dom = createDom(root, {
    event() {}, mountEditor() {},
    key: (instance, bytes) => sent.push([instance, kindOf(bytes)]),
    view: (bytes) => views.push(kindOf(bytes)),
    sealed: (ev) => secrets.holds(ev),
  });
  dom.setKeys(INSTANCE.CORE, keyTable(["KeyK"]));
  dom.setKeys(INSTANCE.RUN, keyTable(["KeyA", "Enter", "Escape"]));
  const press = (el, code, kind = "keydown", more = {}) => {
    const ev = { type: kind, target: el, code, key: code, prevented: false, preventDefault() { ev.prevented = true; }, ...more };
    for (const l of [...(doc.listeners[kind] || [])]) l.f(ev);
    return ev;
  };
  const dialog = () => doc.body.childNodes.find((n) => n.localName === "dialog");
  const field = () => dialog().childNodes.find((n) => n.localName === "input");
  return { doc, root, dom, clock, secrets, sent, views, press, dialog, field };
}

const ASK = { file: "app.bench", origin: "https://a.example", secret: "a_key" };

test("what is typed in the dialog reaches neither instance, and the browser keeps its own action", () => {
  const s = rig();
  void s.secrets.ask(ASK);
  for (const code of ["KeyK", "KeyA", "Escape"]) {
    const ev = s.press(s.field(), code);
    s.press(s.field(), code, "keyup");
    assert.equal(ev.prevented, false, code);
  }
  assert.deepEqual(s.sent, []);
});

test("the Return that uses the key sends nothing, though its key-up and repeat land on the page", () => {
  const s = rig();
  void s.secrets.ask(ASK);
  const field = s.field();
  field.value = KEY;
  s.clock.t = 1000;
  s.press(field, "Enter");
  field.dispatch("keydown", { key: "Enter" });
  assert.equal(s.dialog(), undefined);
  s.press(s.doc.body, "Enter", "keydown", { repeat: true });
  s.press(s.doc.body, "Enter", "keyup");
  assert.deepEqual(s.sent, []);
  s.press(s.doc.body, "KeyA");
  s.press(s.doc.body, "KeyA", "keyup");
  assert.deepEqual(s.sent, [[INSTANCE.RUN, EVENT.KEY_DOWN], [INSTANCE.RUN, EVENT.KEY_UP]]);
});

test("Escape in the dialog lets go of nothing the page holds", () => {
  const s = rig();
  const enc = new TextEncoder();
  const A = VIEW_NODE_BASE;
  const patches = [OP.CREATE, A, 0, 0, 0, 3, OP.LISTEN, A, EVENT.POINTER_DOWN, OP.LISTEN, A, EVENT.POINTER_MOVE];
  s.dom.apply(/** @type {any} */ ({ patches: Uint32Array.from(patches), str: (at, len) => new TextDecoder().decode(enc.encode("div").subarray(at, at + len)) }));
  const handle = s.root.childNodes[0];
  handle.setPointerCapture = () => {};
  handle.releasePointerCapture = () => {};
  handle.dispatch("pointerdown", { pointerId: 4, clientX: 1, clientY: 1 });
  void s.secrets.ask(ASK);
  s.press(s.dialog(), "Escape");
  assert.deepEqual(s.views, [EVENT.POINTER_DOWN]);
});

test("a held write opened over a key's dialog has it raised again, and a press at once after it is not the write's", () => {
  const s = rig();
  const raised = [];
  const presses = [];
  const doc = s.doc;
  const root = doc.createElement("host");
  doc.body.appendChild(root);
  let sealed = false;
  const dom = createDom(root, { event() {}, mountEditor() {}, view: (bytes) => presses.push(kindOf(bytes)), sealed: (ev) => sealed && ev.type === "click", raised: () => raised.push(1) });
  const enc = new TextEncoder();
  const texts = ["div", "class", "wb-held", "dialog", "data-wb-shown", "1", "button"];
  const at = new Map();
  let blob = "";
  for (const t of texts) { at.set(t, [blob.length, t.length]); blob += t; }
  const str = (off, len) => blob.slice(off, off + len);
  const held = 5, box = 6, send = 7;
  const patches = [
    OP.CREATE, held, 0, 0, ...at.get("div"), OP.ATTR, held, ...at.get("class"), ...at.get("wb-held"),
    OP.CREATE, box, held, 0, ...at.get("dialog"),
    OP.CREATE, send, box, 0, ...at.get("button"), OP.LISTEN, send, EVENT.ACTIVATE,
    OP.ATTR, box, ...at.get("data-wb-shown"), ...at.get("1"),
  ];
  dom.apply(/** @type {any} */ ({ patches: Uint32Array.from(patches), str }));
  void enc;
  assert.deepEqual(raised, [1]);
  const button = root.childNodes[0].childNodes[0].childNodes[0];
  sealed = true;
  button.dispatch("click", { timeStamp: 1 });
  assert.deepEqual(presses, []);
  sealed = false;
  button.dispatch("click", { timeStamp: 2 });
  assert.deepEqual(presses, [EVENT.ACTIVATE]);
});
