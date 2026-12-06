// The boundary: the built wasm, the page's own driver and decoder, and the DOM patcher over a
// minimal fake DOM. Skips when the wasm has not been built (see crates/wb-wasm/README.md).
import { test } from "node:test";
import assert from "node:assert/strict";
import { instantiateCore, skip } from "./wasm.mjs";
import { EVENT, FLAGS, HEADER, OP, readFrame, REQUEST } from "../abi.js";
import { createDom, requestsOf } from "../dom.js";
import { makeCore } from "../host.js";
import { highlightHtml } from "../text-input.js";


const DOC = "bench 1\nfn one() -> int { return 1 }\nfn pts() -> [vec2] { return [vec2(0.0, 0.0), vec2(1.0, 2.0)] }\n";

async function boot() {
  const { instance } = await instantiateCore();
  const core = makeCore(instance.exports);
  const call = (op, ...args) => {
    const r = core.run(op, args);
    return { code: typeof r.buf === "number" ? r.buf : r.buf.byteLength, frame: r.buf instanceof ArrayBuffer && op !== "text" ? readFrame(r.buf) : null, raw: r.buf };
  };
  return { core, call, x: instance.exports };
}

/** A fake DOM with only what dom.js uses. */
function fakeDocument() {
  class El {
    constructor(tag) { this.tag = tag; this.children = []; this.attrs = {}; this.listeners = {}; this.parent = null; this._text = ""; }
    appendChild(c) { c.parent = this; this.children.push(c); return c; }
    setAttribute(k, v) { this.attrs[k] = v; }
    addEventListener(k, f) { (this.listeners[k] ||= []).push(f); }
    set textContent(t) { this.children = []; this._text = t; }
    get textContent() { return this._text + this.children.map((c) => c.textContent).join(""); }
    contains(o) { for (let n = o; n; n = n.parent) if (n === this) return true; return false; }
    remove() { if (this.parent) this.parent.children = this.parent.children.filter((c) => c !== this); this.parent = null; }
    find(tag) { return this.children.flatMap((c) => (c.tag === tag ? [c] : [])).concat(this.children.flatMap((c) => c.find(tag))); }
  }
  globalThis.document = { createElement: (t) => new El(t), createElementNS: (_ns, t) => new El(t) };
  return El;
}

test("init builds the chrome through the page's decoder and patcher", { skip }, async () => {
  const El = fakeDocument();
  const { call } = await boot();
  const root = new El("div");
  const events = [];
  let mounted = null;
  const dom = createDom(root, { event: (...a) => events.push(a), mountEditor: (id, el) => { mounted = [id, el]; } });
  const { frame } = call("init");
  assert.equal(frame.flags & FLAGS.STALE, 0);
  dom.apply(frame);
  assert.ok(mounted, "the editor widget was mounted");
  assert.equal(root.find("select").length, 1);
  assert.equal(root.find("button")[0].textContent, "Download page");
  root.find("button")[0].listeners.click[0]();
  assert.deepEqual(events[0].slice(1), [EVENT.CLICK, 0]);
});

test("load, settle and choose: the result reaches the DOM and the window has the text", { skip }, async () => {
  const El = fakeDocument();
  const { call } = await boot();
  const root = new El("div");
  const dom = createDom(root, { event() {}, mountEditor() {} });
  dom.apply(call("init").frame);
  const opened = call("load", "a.bench", DOC, 0).frame;
  dom.apply(opened);
  assert.equal(opened.windowText, DOC);
  assert.equal(opened.diags.length, 0);
  assert.ok(opened.spans.length > 10);
  const timer = requestsOf(opened).find((r) => r.kind === REQUEST.TIMER);
  assert.equal(timer.a, 250);
  const settled = call("tick", 400).frame;
  dom.apply(settled);
  assert.match(root.textContent, /Result\s*1/);
  assert.match(root.textContent, /ok/);
  // The picker is a select with an option per function; choosing the plot draws an svg path.
  const select = root.find("select")[0];
  assert.deepEqual(select.find("option").map((o) => o.textContent), ["one", "pts"]);
  dom.apply(call("event", 4, EVENT.CHANGE, 1, 500).frame);
  assert.equal(root.find("path").length, 1);
});

test("an edit is a flat call: the frame stays small however large the document is", { skip }, async () => {
  const { call } = await boot();
  const big = "bench 1\n" + "let a = 1\n".repeat(20000);
  call("load", "big.bench", big, 0);
  call("window", 100, 140);
  const f = call("edit", 5000, 5000, "x", 10).frame;
  assert.equal(f.textLen, big.length + 1);
  assert.ok(f.windowText.length < 1000, "the window is a few dozen lines, not the document");
  assert.ok(f.spans.length < 400);
  assert.equal(f.winLo, 100);
});

test("a failing edit range is refused with -1; undo of nothing is -2; the history clears on load", { skip }, async () => {
  const { call } = await boot();
  call("init");
  call("load", "a.bench", "bench 1\n// \u{1F600}\n", 0);
  assert.equal(call("edit", 12, 12, "x", 1).code, -1);
  assert.equal(call("undo", 2).code, -2);
  call("edit", 8, 8, "y", 3);
  assert.ok(call("undo", 4).frame.hasEdit);
  call("edit", 8, 8, "y", 5);
  call("load", "b.bench", "bench 1\n", 6);
  assert.equal(call("undo", 7).code, -2, "an old step must not edit the new document");
});

test("a panic traps, leaves its message readable, and a fresh instance carries on with the text kept", { skip }, async () => {
  const { core, call } = await boot();
  call("init");
  assert.throws(() => call("crash"), /unreachable|RuntimeError/);
  assert.match(core.panicMessage(), /crash_for_test/);
  const second = await boot();
  second.call("init");
  const f = second.call("load", "a.bench", DOC, 0).frame;
  assert.equal(f.windowText, DOC);
  const n = second.call("notice", core.panicMessage()).frame;
  assert.match(n.panic, /crash_for_test/);
});

test("the text check returns the core's text as UTF-16", { skip }, async () => {
  const { call } = await boot();
  call("init");
  const text = "bench 1\n// \u{1F600} héllo\n";
  call("load", "a.bench", text, 0);
  const r = call("text");
  assert.equal(new TextDecoder("utf-16le").decode(r.raw), text);
});

test("frames name the version the page was generated for", { skip }, async () => {
  const { call } = await boot();
  const raw = call("init");
  assert.ok(raw.code > HEADER.WORDS * 4);
  const buf = raw.raw.slice(0);
  new Uint32Array(buf)[HEADER.VERSION] = 99;
  assert.throws(() => readFrame(buf), /frame version 99/);
});

test("highlighting paints the window with classes and underlines a finding with its message", () => {
  const frame = {
    windowText: "let x = 1 // note\n",
    lineStarts: new Uint32Array([0, 18]),
    spans: new Uint32Array([0, 3, 1, 8, 9, 2, 10, 17, 5]),
    diags: new Uint32Array([8, 9, 12, 0, 0, 4]),
    str: (off, len) => "oops".slice(off, off + len),
  };
  const html = highlightHtml(frame);
  assert.match(html, /<span class="k-kw">let<\/span>/);
  assert.match(html, /<span class="k-num err" title="oops">1<\/span>/);
  assert.match(html, /<span class="k-com">\/\/ note<\/span>/);
  assert.ok(html.endsWith("\n"));
  assert.equal(highlightHtml({ ...frame, windowText: "a<b&\"c\"", lineStarts: new Uint32Array([0, 8]), spans: new Uint32Array(), diags: new Uint32Array() }), "a&lt;b&amp;&quot;c&quot;\n");
});

test("the patch opcodes the decoder knows are the ones the schema generated", () => {
  assert.deepEqual(Object.values(OP).sort((a, b) => a - b), [1, 2, 3, 4, 5, 6, 7]);
});

test("the settled run is compiled code: the page's imports instantiate and call it", { skip }, async () => {
  const El = fakeDocument();
  const { instance, counters } = await instantiateCore();
  const core = makeCore(instance.exports);
  const root = new El("div");
  const dom = createDom(root, { event() {}, mountEditor() {} });
  const send = (op, ...args) => readFrame(core.run(op, args).buf);
  dom.apply(send("init"));
  dom.apply(send("load", "a.bench", DOC, 0));
  assert.equal(counters.instantiate, 0, "nothing runs before the page settles");
  dom.apply(send("tick", 400));
  assert.match(root.textContent, /Result\s*1/, "the answer is the interpreter's");
  assert.equal(counters.instantiate, 1, "the function was compiled and instantiated once");
  assert.equal(counters.call, 1, "and its entry was called through the page's `call` import");
});
