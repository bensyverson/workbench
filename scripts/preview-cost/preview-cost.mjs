// What one slider preview costs in the wasm (leaf 7ifUxY): Lens Bench opened as the page opens it (the editor core and
// the run worker, two instances of the wasm-dev build), every panel sized and measured, then each of its three sliders
// dragged: per preview, the run worker's `liveevent` (an INPUT on the range) and the measure answers after it, timed in
// node. `node scripts/preview-cost/preview-cost.mjs [--wasm <path>] [--n <previews per slider>]`; README.md beside it.
// @ts-nocheck
import { readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { encodeEvent, encodeOpen, EVENT, OP, PATCH_ARGS, readFrame, REQUEST } from "../../web/abi.js";
import { requestsOf } from "../../web/dom.js";
import { makeCore } from "../../web/host.js";
import { createMeasure } from "../../web/measure.js";
import { coreImports } from "../../web/compiled.js";
import { wasmPath } from "../../web/test/wasm.mjs";

const arg = (name, dflt) => {
  const i = process.argv.indexOf(name);
  return i < 0 ? dflt : process.argv[i + 1];
};
const WASM = arg("--wasm", wasmPath);
const N = Number(arg("--n", "15"));
const ROOT = fileURLToPath(new URL("../../examples/lens-bench/", import.meta.url));

function instance(bytes) {
  const box = { x: null };
  const inst = new WebAssembly.Instance(new WebAssembly.Module(bytes), coreImports(() => box.x));
  box.x = inst.exports;
  return makeCore(inst.exports);
}

const send = (core, op, ...args) => core.run(op, args).buf;

/** The workbench and its two packages, as the page's file picker opens a folder. */
function opened() {
  const enc = new TextEncoder();
  const pkg = (label) => ({
    label,
    files: readdirSync(`${ROOT}packages/${label}`)
      .filter((f) => f.endsWith(".bench") || f.endsWith(".json"))
      .map((f) => ({ path: f, bytes: enc.encode(readFileSync(`${ROOT}packages/${label}/${f}`, "utf8")) })),
  });
  const text = readFileSync(`${ROOT}lens-bench.bench`, "utf8");
  return encodeOpen({ program: { name: "lens-bench.bench", text }, packages: [pkg("lensbench"), pkg("scene")] });
}

/** The patches of a frame, decoded: `{ op, a, str(i) }` with the string arguments read from the blob. */
function patches(frame) {
  const out = [];
  const p = frame.patches;
  for (let i = 0; i < p.length; ) {
    const op = p[i];
    const a = Array.from(p.subarray(i + 1, i + 1 + PATCH_ARGS[op - 1]));
    i += 1 + PATCH_ARGS[op - 1];
    out.push({ op, a, s: (k) => frame.str(a[k], a[k + 1]) });
  }
  return out;
}

const measure = createMeasure(() => ({ measureText: (t) => ({ width: [...t].length * 5.5 }) }));

/** Answers the run worker's measure requests in `frame` and those its answers make; how many patches came. */
function drain(runner, frame) {
  let count = frame.patches.length ? patches(frame).length : 0;
  let asks = requestsOf(frame).filter((r) => r.kind === REQUEST.MEASURE);
  for (let round = 0; asks.length && round < 40; round++) {
    const next = [];
    for (const r of asks) {
      const answer = measure.answer(new Uint8Array(frame.blob.slice(r.a, r.a + r.b)));
      const f = readFrame(send(runner, "livemeasured", answer));
      count += patches(f).length;
      next.push(...requestsOf(f).filter((q) => q.kind === REQUEST.MEASURE).map((q) => ({ ...q, frame: f })));
    }
    asks = next.map((q) => q);
    if (asks.length) frame = asks[0].frame;
  }
  return count;
}

const bytes = readFileSync(WASM);
const editor = instance(bytes);
const runner = instance(bytes);
send(editor, "init");
send(editor, "loadTexts", opened(), 0);
const tick = readFrame(send(editor, "tick", 400));
const run = requestsOf(tick).find((r) => r.kind === REQUEST.RUN);
if (!run) throw new Error("the editor core asked for no run");
const report = send(runner, "runjob", tick.blob.slice(run.a, run.a + run.b));
send(editor, "report", report);
const shown = readFrame(send(runner, "liveshow", 0));
const made = patches(shown);
const ranges = made.filter((p) => p.op === OP.ATTR && p.s(1) === "type" && p.s(3) === "range").map((p) => p.a[0]);
const label = (id) => made.find((p) => p.op === OP.ATTR && p.a[0] === id && p.s(1) === "aria-label")?.s(3);
const panels = made.filter((p) => p.op === OP.ATTR && p.s(1) === "class" && p.s(3).split(" ").includes("wb-panel")).map((p) => p.a[0]);
if (!ranges.length) throw new Error("the page shows no slider");
for (const host of panels) {
  const f = readFrame(send(runner, "liveevent", encodeEvent({ node: host, target: host, kind: EVENT.RESIZE, boxW: 400, boxH: 300 })));
  drain(runner, f);
}
const bounds = { sensor: [10, 100], fnumber: [1, 16], objdist: [200, 5000] };
// a slider's aria-label is its param's first doc line, not its name
const named = { "Sensor diagonal": "sensor", "F-number": "fnumber", "Object distance": "objdist" };
const nameOf = (id) => named[label(id)] ?? label(id);
const sliders = ranges.filter((id) => nameOf(id) in bounds);
if (!sliders.length) throw new Error(`no slider is one of ${Object.keys(bounds)}: ${ranges.map(label)}`);
for (const node of sliders) {
  const name = nameOf(node);
  const [lo, hi] = bounds[name] ?? [0, 1];
  for (let pass = 0; pass < 2; pass++) {
    let event = 0, answers = 0, count = 0;
    for (let i = 0; i < N; i++) {
      const v = lo + ((hi - lo) * (i + 0.5)) / N;
      let t = performance.now();
      const f = readFrame(send(runner, "liveevent", encodeEvent({ node, target: node, kind: EVENT.INPUT, value: String(v) })));
      event += performance.now() - t;
      t = performance.now();
      count += drain(runner, f);
      answers += performance.now() - t;
    }
    console.log(`WASM PREVIEW ${name} pass${pass}: event ${(event / N).toFixed(1)} ms, measure answers ${(answers / N).toFixed(1)} ms per preview, ${Math.round(count / N)} patches/preview`);
  }
}
