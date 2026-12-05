// Measures the first page slice headless: wasm size, cold start, frame sizes and apply cost, and
// the per-key trip through a worker thread for the editor spike's core (before) and the
// product's (after), on a 347-line file and a 10,000-line file.
//
//   cargo build --release --target wasm32-unknown-unknown -p wb-wasm
//   cargo build --release --target wasm32-unknown-unknown --manifest-path spike/editor/core/Cargo.toml
//   node scripts/page-slice/measure.mjs
//
// There is no browser here: nothing below includes layout, paint or a textarea, so the figures
// are the wasm, the copy and the message legs only (see the findings note for what that leaves out).
import { readFileSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { Worker } from "node:worker_threads";
import { fileURLToPath } from "node:url";
import { readFrame } from "../../web/abi.js";
import { createDom } from "../../web/dom.js";
import { makeCore } from "../../web/host.js";

const rel = (p) => fileURLToPath(new URL(p, import.meta.url));
const productWasm = rel("../../target/wasm32-unknown-unknown/release/wb_wasm.wasm");
const spikeWasm = rel("../../spike/editor/core/target/wasm32-unknown-unknown/release/editor_core.wasm");
const spikeDriver = readFileSync(rel("../../spike/editor/core-driver.js"), "utf8");
const optics = readFileSync(rel("../../spike/editor/optics.bench"), "utf8");
const demo = readFileSync(rel("../../crates/wb-core/tests/fixtures/demo.bench"), "utf8");
const generateLarge = new Function(readFileSync(rel("../../spike/editor/corpus.js"), "utf8") + "; return generateLarge;")();
const large = generateLarge(optics, 10000);

const pct = (a, p) => (a.length ? a.slice().sort((x, y) => x - y)[Math.min(a.length - 1, Math.floor((a.length * p) / 100))] : NaN);
const f = (n) => (Number.isFinite(n) ? n.toFixed(3) : "-");
const row = (label, a) => console.log(`  ${label.padEnd(44)} median ${f(pct(a, 50))} ms, p95 ${f(pct(a, 95))} ms`);
const time = (fn) => { const t = performance.now(); const r = fn(); return [performance.now() - t, r]; };

// ---- size ------------------------------------------------------------------------------------
const bytes = readFileSync(productWasm);
console.log(`wasm: ${bytes.length} bytes, gzip -9 ${gzipSync(bytes, { level: 9 }).length} bytes`);

// ---- cold start --------------------------------------------------------------------------------
{
  const t0 = performance.now();
  const mod = await WebAssembly.compile(bytes);
  const t1 = performance.now();
  const instance = await WebAssembly.instantiate(mod, {});
  const t2 = performance.now();
  const core = makeCore(instance.exports);
  const call = (op, ...args) => { const r = core.run(op, args); return r.buf instanceof ArrayBuffer ? readFrame(r.buf) : null; };
  call("init");
  const t3 = performance.now();
  call("load", "optics.bench", demo, 0);
  const t4 = performance.now();
  call("tick", 1000);
  const t5 = performance.now();
  console.log(`cold start in this process (node ${process.version}): compile ${f(t1 - t0)} ms, instantiate ${f(t2 - t1)} ms, init frame ${f(t3 - t2)} ms, load demo + first frame ${f(t4 - t3)} ms, first settle (check + run spot diagram) ${f(t5 - t4)} ms`);
}

// ---- frames ------------------------------------------------------------------------------------
{
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const core = makeCore(instance.exports);
  const raw = (op, ...args) => core.run(op, args).buf;
  // A fake DOM with just what dom.js needs; costs here are the patch walk, not a browser's.
  class El {
    constructor() { this.children = []; this.parent = null; this._t = ""; }
    appendChild(c) { c.parent = this; this.children.push(c); return c; }
    setAttribute() {}
    addEventListener() {}
    set textContent(t) { this.children = []; this._t = t; }
    get textContent() { return this._t; }
    contains(o) { for (let n = o; n; n = n.parent) if (n === this) return true; return false; }
    remove() {}
  }
  globalThis.document = { createElement: () => new El(), createElementNS: () => new El() };
  const fresh = () => createDom(new El(), { event() {}, mountEditor() {} });
  const freshWithChrome = () => { const d = fresh(); d.apply(readFrame(raw("init"))); return d; };
  raw("load", "optics.bench", demo, 0);
  raw("tick", 1000);
  // The picker is node 4 (wb_core::page::PICKER); a change event carries the option's index.
  const table = raw("event", 4, 2, 1, 1100);
  const plot = raw("event", 4, 2, 0, 1200);
  console.log("frames (bytes; decode = abi.js readFrame; apply = dom.js patch walk on a fake DOM, a fresh page each time):");
  for (const [name, mk] of [["init (the chrome)", () => raw("init")], ["load of the demo", () => raw("load", "optics.bench", demo, 0)], ["settled spot diagram (216 points)", () => plot], ["first-order table", () => table]]) {
    const buf = mk();
    const dec = [], app = [];
    for (let i = 0; i < 200; i++) {
      const dom = name.startsWith("init") ? fresh() : freshWithChrome();
      const [d, fr] = time(() => readFrame(buf));
      dec.push(d);
      const [a] = time(() => dom.apply(fr));
      app.push(a);
    }
    console.log(`  ${name.padEnd(36)} ${String(buf.byteLength).padStart(7)} bytes; decode median ${f(pct(dec, 50))} ms; apply median ${f(pct(app, 50))} ms`);
  }
  // The encode side: one wasm call that only builds and encodes a window frame.
  const win = [];
  raw("load", "big.bench", large, 0);
  for (let i = 0; i < 100; i++) { const [d] = time(() => raw("window", 4000, 4120)); win.push(d); }
  row("window frame, 120 lines of 10,000 (wasm + copy)", win);
}

// ---- per-key trip through a worker thread --------------------------------------------------------
async function worker(kind) {
  const w = new Worker(rel("./key-worker.mjs"), { workerData: { kind, wasmPath: kind === "product" ? productWasm : spikeWasm, spikeDriver } });
  await new Promise((res) => w.once("message", res));
  let id = 0;
  const waiting = new Map();
  w.on("message", (m) => { const p = waiting.get(m.id); if (p) { waiting.delete(m.id); p(m); } });
  const now = () => performance.timeOrigin + performance.now();
  return {
    call: (op, args) => new Promise((res) => { const i = ++id; const post = now(); waiting.set(i, (m) => res({ ...m, post, mrecv: now() })); w.postMessage({ id: i, op, args }); }),
    stop: () => w.terminate(),
  };
}

/** The spike page's per-key work on the main thread: build the new box value and diff it against the old. */
function spikeDiff(a, b, caret) {
  const max = Math.min(a.length, b.length);
  let pre = 0;
  while (pre < max && a.charCodeAt(pre) === b.charCodeAt(pre)) pre++;
  let suf = 0;
  const smax = max - pre;
  while (suf < smax && a.charCodeAt(a.length - 1 - suf) === b.charCodeAt(b.length - 1 - suf)) suf++;
  suf = Math.max(0, Math.min(suf, b.length - caret));
  pre = Math.min(pre, max - suf);
  return { start: pre, end: a.length - suf, text: b.slice(pre, b.length - suf) };
}

console.log("per key through a worker thread (200 keys, 25 ms apart in the core's clock; legs in ms; no layout or paint):");
for (const [label, text] of [["347 lines", optics], ["10,000 lines", large]]) {
  for (const kind of ["spike", "product"]) {
    const w = await worker(kind);
    if (kind === "product") { await w.call("init", []); await w.call("load", ["a.bench", text, 0]); await w.call("window", [4000, 4080]); }
    else { await w.call("setPolicy", [0]); await w.call("setWindow", [4000, 4080]); await w.call("setText", [text, 0]); }
    let box = text, pos = text.length >> 1, clock = 1e6;
    const legs = { pre: [], toWorker: [], wasm: [], fromWorker: [], decode: [], total: [], bytes: [] };
    for (let i = 0; i < 200; i++) {
      clock += 400;
      const t0 = performance.now();
      let args, op;
      if (kind === "spike") {
        // The spike page: the new box value, then a whole-text diff to find the edit.
        const next = box.slice(0, pos) + "x" + box.slice(pos);
        const d = spikeDiff(box, next, pos + 1);
        box = next;
        op = "edit"; args = [d.start, d.end, d.text, clock];
      } else {
        // The product page: the selection and the typed character, no read of the text.
        op = "edit"; args = [pos, pos, "x", clock];
      }
      const t1 = performance.now();
      const r = await w.call(op, args);
      const t2 = performance.now();
      if (r.buf instanceof ArrayBuffer && kind === "product") readFrame(r.buf);
      const t3 = performance.now();
      pos++;
      legs.pre.push(t1 - t0);
      legs.toWorker.push(r.t.wrecv - r.post);
      legs.wasm.push(r.t.wdone - r.t.wrecv);
      legs.fromWorker.push(r.mrecv - r.t.wsend);
      legs.decode.push(t3 - t2);
      legs.total.push(t3 - t0);
      legs.bytes.push(r.buf instanceof ArrayBuffer ? r.buf.byteLength : 0);
    }
    console.log(` ${label}, ${kind === "spike" ? "before (spike core, whole-text diff)" : "after  (product core, flat edit)"}:`);
    row("main thread before posting", legs.pre);
    row("post to worker", legs.toWorker);
    row("wasm call (edit, reparse, window frame)", legs.wasm);
    row("worker to main", legs.fromWorker);
    row("decode frame (product only)", legs.decode);
    row("key to decoded frame", legs.total);
    console.log(`  frame bytes median ${pct(legs.bytes, 50)}`);
    w.stop();
  }
}
