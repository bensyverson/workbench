// Runs editor.js against a fake DOM in node (main-thread mode, no Worker, no real IME) to catch runtime errors: node spike/editor/fake-dom-check.mjs
import { readFileSync } from "node:fs";
const dir = new URL("./", import.meta.url).pathname;
const els = {};
class El {
  constructor(id) { this.id = id; this.handlers = {}; this.style = {}; this.value = ""; this._s = 0; this._e = 0; this.scrollTop = 0; this.scrollLeft = 0; this.clientHeight = 420; this.textContent = ""; this.innerHTML = ""; }
  addEventListener(t, f) { (this.handlers[t] ||= []).push(f); }
  dispatchEvent(ev) { for (const f of this.handlers[ev.type] || []) f(ev); }
  get selectionStart() { return this._s; } get selectionEnd() { return this._e; }
  setSelectionRange(a, b) { this._s = a; this._e = b; }
  setRangeText(t, a, b, mode) { this.value = this.value.slice(0, a) + t + this.value.slice(b); if (mode === "end") this._s = this._e = a + t.length; }
  focus() {}
}
globalThis.document = { getElementById: (id) => (els[id] ||= new El(id)) };
globalThis.requestAnimationFrame = (f) => setTimeout(f, 0);
globalThis.InputEvent = class { constructor(type, o) { this.type = type; Object.assign(this, o); this.timeStamp = performance.now(); } };
globalThis.location = { protocol: "node:" };
globalThis.fetch = async (name) => { const b = readFileSync(dir + name); return { ok: true, arrayBuffer: async () => b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), text: async () => b.toString("utf8") }; };
globalThis.getSelection = () => ({});
const load = (f) => (0, eval)(readFileSync(dir + f, "utf8") + "\n//# sourceURL=" + f);
load("corpus.js"); load("core-driver.js");
globalThis.generateLarge = generateLarge; globalThis.makeCoreDriver = makeCoreDriver; globalThis.readFrame = readFrame;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// Not Worker: use main mode.
globalThis.Worker = undefined;
const code = readFileSync(dir + "editor.js", "utf8").replace('await startCore("worker");', 'await startCore("main");');
(0, eval)(code);
await sleep(500);
const ta = els.ta;
console.log("status:", els.status.innerHTML.slice(0, 200));
console.log("hl html length", els.hlin.innerHTML.length, els.hlin.innerHTML.slice(0, 120));
const type = async (ch) => { const p = ta.selectionEnd; ta.setRangeText(ch, p, p, "end"); ta.dispatchEvent(new InputEvent("input", { inputType: "insertText", data: ch })); await sleep(5); };
await els.type50.onclick();
console.log("after type50:", els.status.innerHTML.slice(0, 260));
await sleep(400);
console.log(els.copy.textContent.slice(0, 700));
await els.paste.onclick();
await sleep(300);
await els.verify.onclick();
console.log("verify:", els.auto.innerHTML);
// undo through key handler
const kd = (key, shift = false) => ta.dispatchEvent({ type: "keydown", key, metaKey: true, ctrlKey: false, altKey: false, shiftKey: shift, preventDefault() {} });
const before = ta.value.length;
kd("z"); await sleep(300);
console.log("undo paste: length", before, "->", ta.value.length);
kd("z"); await sleep(100); kd("z", true); await sleep(200);
els.verify.onclick(); await sleep(200);
console.log("verify:", els.auto.innerHTML);
// IME: composition
ta.dispatchEvent({ type: "compositionstart" });
const p = ta.selectionEnd;
for (const s of ["k", "ki", "漢"]) { const cur = ta.selectionEnd; ta.setRangeText(s, p, cur, "end"); ta.dispatchEvent(Object.assign(new InputEvent("input", { inputType: "insertCompositionText" }), { isComposing: true })); await sleep(5); }
ta.dispatchEvent({ type: "compositionend", data: "漢" }); await sleep(200);
console.log("after IME:", els.status.innerHTML);
// emoji
await type("\u{1F600}"); await type("a"); await sleep(50);
await els.verify.onclick(); console.log("verify:", els.auto.innerHTML);
// switch to the large file
els.src.value = "large"; await els.src.onchange(); await sleep(200);
console.log("large:", els.status.innerHTML.slice(0, 200));
await els.type50.onclick(); await sleep(300);
console.log(JSON.stringify(JSON.parse(els.copy.textContent).keys));
console.log("errors:", JSON.parse(els.copy.textContent).errors);
process.exit(0);
