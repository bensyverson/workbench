// web/dom.js routes keys by data: the tables the two instances publish (`KEYS`), the marks that say a node's keys are its
// own (`data-wb-keys`), and the browser's own typing controls. No browser: view-dom.mjs is a fake. The words of a key
// table are the core's (`wb_abi::KeyTable`); web/test/fixtures/key-table-bytes.hex holds both writers to one set of bytes.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { EVENT, EVENT_WORDS, KEY_MARK, KEY_MODS, MESSAGE_KIND, MODS, OP, REQUEST, VERSION, VIEW_NODE_BASE, readKeyTable } from "../abi.js";
import { INSTANCE, createDom, requestsOf } from "../dom.js";
import { installViewDom } from "./view-dom.mjs";

/** An encoded key table, as the core writes it. */
function keyTable(entries) {
  const enc = new TextEncoder();
  const parts = [];
  const word = (n) => { const b = new Uint8Array(4); new DataView(b.buffer).setUint32(0, n, true); parts.push(b); };
  const str = (s) => { const b = enc.encode(s); word(b.length); parts.push(b); };
  word(VERSION);
  word(MESSAGE_KIND.KEYS);
  word(entries.length);
  for (const e of entries) { str(e.code); str(e.key ?? ""); word(e.mods ?? 0); }
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) { out.set(p, at); at += p.length; }
  return out;
}

function decodeKey(bytes) {
  const w = new Uint32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4);
  const len = w[EVENT_WORDS.VALUE_LEN];
  const at = (EVENT_WORDS.WORDS + w[EVENT_WORDS.UNDER_LEN]) * 4;
  return { node: w[EVENT_WORDS.NODE], kind: w[EVENT_WORDS.KIND], mods: w[EVENT_WORDS.MODS], pointer: w[EVENT_WORDS.POINTER], value: new TextDecoder().decode(bytes.subarray(at, at + len)) };
}

function rig() {
  const { doc, root } = installViewDom();
  const win = { listeners: {}, addEventListener(k, f) { (this.listeners[k] ||= []).push(f); } };
  doc.defaultView = win;
  const keys = [];
  const dom = createDom(root, { event() {}, mountEditor() {}, key: (instance, bytes) => keys.push({ instance, ...decodeKey(bytes) }) });
  const target = doc.createElement("div");
  root.appendChild(target);
  /** Presses `init` on `el`; answers the event so a test can see whether the page stopped the browser's own action. */
  const press = (el, init, kind = "keydown") => {
    const ev = { type: kind, target: el, prevented: false, preventDefault() { ev.prevented = true; }, ...init };
    for (const l of [...(doc.listeners[kind] || [])]) l.f(ev);
    return ev;
  };
  return { doc, root, dom, keys, target, win, press };
}

const undo = { code: "KeyZ", key: "z", mods: MODS.META };

test("a table the core wrote reads back, and the writers agree byte for byte", () => {
  const entries = [{ code: "KeyZ", key: "z", mods: MODS.META }, { code: "ArrowLeft", key: "", mods: KEY_MODS.ANY }];
  const bytes = keyTable(entries);
  assert.deepEqual(readKeyTable(bytes), entries);
  const hex = [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
  assert.equal(hex, readFileSync(new URL("./fixtures/key-table-bytes.hex", import.meta.url), "utf8").trim());
  assert.throws(() => readKeyTable(bytes.subarray(0, bytes.length - 2)), /malformed key table/);
  assert.throws(() => readKeyTable(new Uint8Array(12)), /another version/);
});

test("a key a table has goes to that instance, and the browser's action is stopped exactly then", () => {
  const { dom, keys, target, press } = rig();
  dom.setKeys(INSTANCE.RUN, keyTable([{ code: "KeyA" }, { code: "ArrowLeft", mods: KEY_MODS.ANY }]));
  const a = press(target, { code: "KeyA", key: "a" });
  assert.ok(a.prevented);
  assert.deepEqual(keys, [{ instance: INSTANCE.RUN, node: 0, kind: EVENT.KEY_DOWN, mods: 0, pointer: 1, value: "KeyA" }]);
  const b = press(target, { code: "KeyB", key: "b" });
  assert.ok(!b.prevented, "no table has it");
  assert.equal(keys.length, 1);
  const c = press(target, { code: "ArrowLeft", key: "ArrowLeft", shiftKey: true, altKey: true });
  assert.ok(c.prevented, "ANY takes every modifier");
  assert.equal(keys[1].mods, MODS.SHIFT | MODS.ALT);
  const d = press(target, { code: "KeyA", key: "a", ctrlKey: true });
  assert.ok(!d.prevented, "an entry without modifiers is not a key with Ctrl held");
});

test("the editor core's table is asked first, and a table is kept until the next one", () => {
  const { dom, keys, target, press } = rig();
  dom.setKeys(INSTANCE.RUN, keyTable([{ code: "KeyZ", key: "z", mods: MODS.META }]));
  dom.setKeys(INSTANCE.CORE, keyTable([undo]));
  press(target, { code: "KeyZ", key: "z", metaKey: true });
  assert.deepEqual(keys.map((k) => k.instance), [INSTANCE.CORE]);
  dom.setKeys(INSTANCE.CORE, keyTable([]));
  press(target, { code: "KeyZ", key: "z", metaKey: true });
  assert.deepEqual(keys.map((k) => k.instance), [INSTANCE.CORE, INSTANCE.RUN], "the core's new table is empty");
  dom.clearKeys(INSTANCE.RUN);
  assert.ok(!press(target, { code: "KeyZ", key: "z", metaKey: true }).prevented);
});

test("a table the page cannot read is no table, and says so", () => {
  const { dom, target, press } = rig();
  const saw = [];
  const was = console.error;
  console.error = (...a) => saw.push(a);
  try {
    dom.setKeys(INSTANCE.RUN, keyTable([{ code: "KeyA" }]));
    dom.setKeys(INSTANCE.RUN, new Uint8Array([1, 2, 3]));
  } finally {
    console.error = was;
  }
  assert.equal(saw.length, 1);
  assert.ok(!press(target, { code: "KeyA", key: "a" }).prevented);
});

test("keys typed into a control, or inside a node whose keys are its own, are left alone", () => {
  const { doc, root, dom, keys, target, press } = rig();
  dom.setKeys(INSTANCE.RUN, keyTable([{ code: "KeyA" }, { code: "ArrowLeft", mods: KEY_MODS.ANY }]));
  const own = doc.createElement("div");
  own.setAttribute(KEY_MARK.ATTR, KEY_MARK.OWN);
  const inner = doc.createElement("span");
  own.appendChild(inner);
  root.appendChild(own);
  assert.ok(!press(inner, { code: "KeyA", key: "a" }).prevented, "inside an own mark");
  for (const tag of ["input", "select", "textarea"]) {
    const el = doc.createElement(tag);
    root.appendChild(el);
    assert.ok(!press(el, { code: "KeyA", key: "a" }).prevented, tag);
  }
  const range = doc.createElement("input");
  range.setAttribute("type", "range");
  root.appendChild(range);
  assert.ok(press(range, { code: "KeyA", key: "a" }).prevented, "a range control is not typing");
  const slider = doc.createElement("input");
  slider.setAttribute("type", "range");
  slider.setAttribute(KEY_MARK.ATTR, KEY_MARK.SLIDER);
  root.appendChild(slider);
  assert.ok(!press(slider, { code: "ArrowLeft", key: "ArrowLeft" }).prevented, "a slider key on a slider mark is the slider's");
  assert.ok(press(slider, { code: "KeyA", key: "a" }).prevented, "any other key on it is routed");
  const editable = doc.createElement("div");
  editable.isContentEditable = true;
  root.appendChild(editable);
  assert.ok(!press(editable, { code: "KeyA", key: "a" }).prevented, "an editable box");
  assert.equal(keys.length, 2, "only the range's and the slider's");
  assert.ok(press(target, { code: "KeyA", key: "a" }).prevented, "and a plain node still routes");
});

test("a key-up always goes to the run worker, wherever the focus is, and stops nothing", () => {
  const { doc, root, keys, press } = rig();
  const box = doc.createElement("textarea");
  root.appendChild(box);
  const up = press(box, { code: "KeyA", key: "a", shiftKey: true }, "keyup");
  assert.ok(!up.prevented);
  assert.deepEqual(keys, [{ instance: INSTANCE.RUN, node: 0, kind: EVENT.KEY_UP, mods: MODS.SHIFT, pointer: 0, value: "KeyA" }]);
});

test("the window losing focus is a BLUR for the run worker, with no node", () => {
  const { win, keys } = rig();
  for (const f of win.listeners.blur) f({});
  assert.deepEqual(keys, [{ instance: INSTANCE.RUN, node: 0, kind: EVENT.BLUR, mods: 0, pointer: 0, value: "" }]);
});

test("a letter is matched by the layout first, and by the physical key where the layout's letter is not Latin", () => {
  const { dom, keys, target, press } = rig();
  dom.setKeys(INSTANCE.CORE, keyTable([undo]));
  const meta = { metaKey: true };
  assert.ok(press(target, { code: "KeyZ", key: "z", ...meta }).prevented, "Latin: the letter");
  assert.ok(press(target, { code: "KeyZ", key: "Z", ...meta }).prevented, "case does not matter");
  assert.ok(press(target, { code: "KeyZ", key: "я", ...meta }).prevented, "Cyrillic: the physical key");
  assert.ok(!press(target, { code: "KeyZ", key: "x", ...meta }).prevented, "another Latin letter lies on that key");
  assert.ok(!press(target, { code: "KeyZ", key: ";", ...meta }).prevented, "a symbol is not Z");
  assert.ok(press(target, { code: "KeyB", key: "z", ...meta }).prevented, "the layout's letter, wherever it sits");
  assert.equal(keys.length, 4);
});

test("a key goes with the node it was pressed in, when that node is the instance's own", () => {
  const { root, dom, keys, press } = rig();
  const made = (id) => dom.apply({ patches: Uint32Array.from([OP.CREATE, id, 0, 0, 0, 3]), str: () => "div" });
  made(7);
  made(VIEW_NODE_BASE + 4);
  const [core, run] = root.childNodes.slice(-2);
  dom.setKeys(INSTANCE.RUN, keyTable([{ code: "KeyA" }]));
  dom.setKeys(INSTANCE.CORE, keyTable([undo]));
  press(core, { code: "KeyA", key: "a" });
  press(run, { code: "KeyA", key: "a" });
  press(core, { code: "KeyZ", key: "z", metaKey: true });
  press(run, { code: "KeyZ", key: "z", metaKey: true });
  assert.deepEqual(
    keys.map((k) => [k.instance, k.node]),
    [[INSTANCE.RUN, 0], [INSTANCE.RUN, VIEW_NODE_BASE + 4], [INSTANCE.CORE, 7], [INSTANCE.CORE, 0]],
    "a node of the other instance's is no focus of this one's",
  );
});

test("a matched key names the table entry that matched, one more than its index", () => {
  const { dom, keys, target, press } = rig();
  dom.setKeys(INSTANCE.CORE, keyTable([undo, { code: "KeyY", key: "y", mods: MODS.CTRL }, { code: "KeyZ", key: "z", mods: MODS.CTRL }]));
  dom.setKeys(INSTANCE.RUN, keyTable([{ code: "KeyA" }, { code: "KeyS" }]));
  // a layout that puts z on the physical Y key: the entry for the letter z with Ctrl is the third, whatever the code
  press(target, { code: "KeyY", key: "z", ctrlKey: true });
  press(target, { code: "KeyZ", key: "z", metaKey: true });
  press(target, { code: "KeyS", key: "s" });
  assert.deepEqual(keys.map((k) => [k.instance, k.pointer, k.value]), [
    [INSTANCE.CORE, 3, "KeyY"],
    [INSTANCE.CORE, 1, "KeyZ"],
    [INSTANCE.RUN, 2, "KeyS"],
  ]);
});

test("Space and Enter on a focused button are the button's, and its other keys still route", () => {
  const { doc, root, dom, keys, press } = rig();
  dom.setKeys(INSTANCE.RUN, keyTable([{ code: "Space" }, { code: "Enter" }, { code: "KeyA" }]));
  const button = doc.createElement("button");
  root.appendChild(button);
  assert.ok(!press(button, { code: "Space", key: " " }).prevented, "Space presses a button");
  assert.ok(!press(button, { code: "Enter", key: "Enter" }).prevented, "so does Enter");
  assert.ok(press(button, { code: "KeyA", key: "a" }).prevented);
  assert.equal(keys.length, 1);
});

test("any range control keeps its arrows, marked or not, and a mark that says nothing hides no outer own", () => {
  const { doc, root, dom, keys, press } = rig();
  dom.setKeys(INSTANCE.RUN, keyTable([{ code: "ArrowLeft", mods: KEY_MODS.ANY }, { code: "KeyA" }]));
  const range = doc.createElement("input");
  range.setAttribute("type", "range");
  root.appendChild(range);
  assert.ok(!press(range, { code: "ArrowLeft", key: "ArrowLeft" }).prevented, "an unmarked range");
  assert.ok(press(range, { code: "KeyA", key: "a" }).prevented, "not typing");
  const outer = doc.createElement("div");
  outer.setAttribute(KEY_MARK.ATTR, KEY_MARK.OWN);
  const middle = doc.createElement("div");
  middle.setAttribute(KEY_MARK.ATTR, "");
  const inner = doc.createElement("span");
  middle.appendChild(inner);
  outer.appendChild(middle);
  root.appendChild(outer);
  assert.ok(!press(inner, { code: "KeyA", key: "a" }).prevented, "the outer own still holds");
  assert.equal(keys.length, 1);
});

test("a restarted core's table is forgotten, the run worker's is kept", () => {
  const { dom, target, press } = rig();
  dom.setKeys(INSTANCE.CORE, keyTable([undo]));
  dom.setKeys(INSTANCE.RUN, keyTable([{ code: "KeyA" }]));
  dom.reset();
  assert.ok(!press(target, { code: "KeyZ", key: "z", metaKey: true }).prevented);
  assert.ok(press(target, { code: "KeyA", key: "a" }).prevented);
});

test("a node moves with moveBefore where the browser has it, and by an insert where it does not or cannot", () => {
  const { doc, root, dom } = rig();
  root.textContent = "";
  const enc = new TextEncoder();
  const frame = (ops) => ({ patches: Uint32Array.from(ops.flat()), str: (o, l) => new TextDecoder().decode(enc.encode("div").subarray(o, o + l)) });
  dom.apply(frame([[OP.CREATE, 1, 0, 0, 0, 3], [OP.CREATE, 2, 0, 0, 0, 3], [OP.CREATE, 3, 0, 0, 0, 3]]));
  const [a, b, c] = root.childNodes;
  dom.apply(frame([[OP.MOVE, 3, 0, 1]]));
  assert.deepEqual(root.childNodes, [c, a, b], "plain insert when there is no moveBefore");
  const moved = [];
  root.moveBefore = (el, ref) => { moved.push([el, ref]); root.insertBefore(el, ref); };
  dom.apply(frame([[OP.MOVE, 2, 0, 3]]));
  assert.deepEqual(moved, [[b, c]]);
  assert.deepEqual(root.childNodes, [b, c, a]);
  root.moveBefore = () => { throw new Error("not connected"); };
  dom.apply(frame([[OP.MOVE, 1, 0, 3]]));
  assert.deepEqual(root.childNodes, [b, a, c], "a node that cannot be moved in place is inserted");
  assert.ok(doc);
});

test("requests are seven words, and the sixth argument is read", () => {
  const f = { requests: Uint32Array.from([REQUEST.STORAGE_GET, 1, 2, 0, 0, 0, 9, REQUEST.MORE, 0, 0, 0, 0, 0, 0]) };
  assert.deepEqual(requestsOf(f), [
    { kind: REQUEST.STORAGE_GET, a: 1, b: 2, c: 0, d: 0, e: 0, f: 9 },
    { kind: REQUEST.MORE, a: 0, b: 0, c: 0, d: 0, e: 0, f: 0 },
  ]);
});
