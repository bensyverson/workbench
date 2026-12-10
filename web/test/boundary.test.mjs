// The boundary: the built wasm, the page's own driver and decoder, and the DOM patcher over a
// minimal fake DOM. Skips when the wasm has not been built (see crates/wb-wasm/README.md).
import { test } from "node:test";
import { docArgs } from "./docArgs.mjs";
import assert from "node:assert/strict";
import { instantiateCore } from "./wasm.mjs";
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
    insertBefore(c, before) { c.remove(); const at = before ? this.children.indexOf(before) : this.children.length; this.children.splice(at < 0 ? this.children.length : at, 0, c); c.parent = this; return c; }
    removeAttribute(k) { delete this.attrs[k]; }
    setAttribute(k, v) { this.attrs[k] = v; }
    addEventListener(k, f) { (this.listeners[k] ||= []).push(f); }
    set textContent(t) { this.children = []; this._text = t; }
    get textContent() { return this._text + this.children.map((c) => c.textContent).join(""); }
    contains(o) { for (let n = o; n; n = n.parent) if (n === this) return true; return false; }
    remove() { if (this.parent) this.parent.children = this.parent.children.filter((c) => c !== this); this.parent = null; }
    find(tag) { return this.children.flatMap((c) => (c.tag === tag ? [c] : [])).concat(this.children.flatMap((c) => c.find(tag))); }
  }
  globalThis.document = { createElement: (t) => new El(t), createElementNS: (_ns, t) => new El(t), createTextNode: (d) => { const t = new El("#text"); t._text = String(d); return t; } };
  return El;
}

test("init builds the chrome through the page's decoder and patcher", async () => {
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
  assert.equal(root.find("select").length, 2, "the file picker and the function picker");
  assert.deepEqual(root.find("button").map((b) => b.textContent).filter((t) => /^(Undo|Redo|Download page)$/.test(t)), ["Undo", "Redo", "Download page"]);
  root.find("button").find((b) => b.textContent === "Download page").listeners.click[0]();
  assert.deepEqual(events[0].slice(1), [EVENT.CLICK, 0]);
});

test("load, settle and choose: the result reaches the DOM and the window has the text", async () => {
  const El = fakeDocument();
  const { call } = await boot();
  const root = new El("div");
  /** @type {any[][]} */
  const events = [];
  const dom = createDom(root, { event: (...a) => events.push(a), mountEditor() {} });
  dom.apply(call("init").frame);
  const opened = call("loadTexts", ...docArgs("a.bench", DOC, 0)).frame;
  dom.apply(opened);
  assert.equal(opened.windowText, DOC);
  assert.equal(opened.diags.length, 0);
  assert.ok(opened.spans.length > 10);
  const timer = requestsOf(opened).find((r) => r.kind === REQUEST.TIMER);
  assert.equal(timer.a, 250);
  // The editor core only asks for the run; a second instance (the run worker) does it.
  const settled = call("tick", 400).frame;
  dom.apply(settled);
  assert.equal(root.find("pre").length, 0, "the editor core ran nothing");
  const runner = await boot();
  const job = runRequest(settled);
  const report = runner.core.run("runjob", [job.bytes]).buf;
  dom.apply(call("report", report).frame);
  assert.equal(root.find("pre")[0].textContent, "1");
  assert.match(root.textContent, /ok/);
  // The picker is a select with an option per function; choosing the plot draws an svg path.
  const select = root.find("select")[1];
  assert.deepEqual(select.find("option").map((o) => o.textContent), ["one", "pts"]);
  events.length = 0;
  select.selectedIndex = 1;
  select.listeners.change[0]();
  const chosen = call("event", events[0][0], EVENT.CHANGE, 1, 500).frame;
  dom.apply(chosen);
  const plot = runner.core.run("runjob", [runRequest(chosen).bytes]).buf;
  dom.apply(call("report", plot).frame);
  assert.equal(root.find("path").length, 1);
});

test("an edit is a flat call: the frame stays small however large the document is", async () => {
  const { call } = await boot();
  const big = "bench 1\n" + "let a = 1\n".repeat(20000);
  call("loadTexts", ...docArgs("big.bench", big, 0));
  call("window", 100, 140);
  const f = call("edit", 5000, 5000, "x", 10).frame;
  assert.equal(f.textLen, big.length + 1);
  assert.ok(f.windowText.length < 1000, "the window is a few dozen lines, not the document");
  assert.ok(f.spans.length < 400);
  assert.equal(f.winLo, 100);
});

test("a failing edit range is refused with -1; undo of nothing is -2; the history clears on load", async () => {
  const { call } = await boot();
  call("init");
  call("loadTexts", ...docArgs("a.bench", "bench 1\n// \u{1F600}\n", 0));
  assert.equal(call("edit", 12, 12, "x", 1).code, -1);
  assert.equal(call("undo", 2).code, -2);
  call("edit", 8, 8, "y", 3);
  assert.ok(call("undo", 4).frame.hasEdit);
  call("edit", 8, 8, "y", 5);
  call("loadTexts", ...docArgs("b.bench", "bench 1\n", 6));
  assert.equal(call("undo", 7).code, -2, "an old step must not edit the new document");
});

test("a panic traps, leaves its message readable, and a fresh instance carries on with the text kept", async () => {
  const { core, call } = await boot();
  call("init");
  assert.throws(() => call("crash"), /unreachable|RuntimeError/);
  assert.match(core.panicMessage(), /crash_for_test/);
  const second = await boot();
  second.call("init");
  const f = second.call("loadTexts", ...docArgs("a.bench", DOC, 0)).frame;
  assert.equal(f.windowText, DOC);
  const n = second.call("notice", core.panicMessage()).frame;
  assert.match(n.panic, /crash_for_test/);
});

test("the text check returns the core's text as UTF-16", async () => {
  const { call } = await boot();
  call("init");
  const text = "bench 1\n// \u{1F600} héllo\n";
  call("loadTexts", ...docArgs("a.bench", text, 0));
  const r = call("text");
  assert.equal(new TextDecoder("utf-16le").decode(r.raw), text);
});

test("frames name the version the page was generated for", async () => {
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
  assert.deepEqual(Object.values(OP).sort((a, b) => a - b), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
});

/** The run request a frame carries: `{ job, bytes }`, or undefined. */
function runRequest(frame) {
  const r = requestsOf(frame).find((q) => q.kind === REQUEST.RUN);
  return r && { job: r.c, bytes: frame.blob.slice(r.a, r.a + r.b) };
}

test("the settled run is compiled code on the run worker's instance: the page's imports instantiate and call it, and the editor core's never do", async () => {
  const El = fakeDocument();
  const editor = await instantiateCore();
  const runner = await instantiateCore();
  const core = makeCore(editor.instance.exports);
  const run = makeCore(runner.instance.exports);
  const root = new El("div");
  const dom = createDom(root, { event() {}, mountEditor() {} });
  const send = (op, ...args) => readFrame(core.run(op, args).buf);
  dom.apply(send("init"));
  dom.apply(send("loadTexts", ...docArgs("a.bench", DOC, 0)));
  const settled = send("tick", 400);
  dom.apply(settled);
  const job = runRequest(settled);
  assert.ok(job, "the settle is a request for a run");
  assert.equal(runner.counters.instantiate, 0, "nothing runs before the job is posted");
  const report = run.run("runjob", [job.bytes]).buf;
  assert.ok(report instanceof ArrayBuffer);
  dom.apply(readFrame(core.run("report", [report]).buf));
  assert.equal(root.find("pre")[0].textContent, "1", "the answer is the interpreter's");
  assert.equal(runner.counters.instantiate, 1, "the function was compiled and instantiated once");
  assert.equal(runner.counters.call, 1, "and its entry was called through the page's `call` import");
  assert.deepEqual([editor.counters.instantiate, editor.counters.call], [0, 0], "the editor core never runs a program");
});

test("a report for text an edit has since changed is dropped, and the edit stops no run (nothing replaced is heard)", async () => {
  const editor = await instantiateCore();
  const runner = await instantiateCore();
  const core = makeCore(editor.instance.exports);
  const run = makeCore(runner.instance.exports);
  const send = (op, ...args) => core.run(op, args);
  send("init");
  send("loadTexts", ...docArgs("a.bench", DOC, 0));
  const job = runRequest(readFrame(send("tick", 400).buf));
  const edited = readFrame(send("edit", 0, 0, "\n", 410).buf);
  assert.ok(!requestsOf(edited).some((r) => r.kind === REQUEST.RUN || r.kind === 5), "an edit asks nothing of the run worker");
  const late = run.run("runjob", [job.bytes]).buf;
  assert.equal(core.run("report", [late]).buf, 0, "a stale result never paints");
  assert.equal(core.run("runfailed", [job.job, "late"]).buf, 0, "nor does a late failure");
  assert.equal(core.run("report", [new Uint8Array([1, 2, 3]).buffer]).buf, -3, "bytes that are not a report are refused");
});
