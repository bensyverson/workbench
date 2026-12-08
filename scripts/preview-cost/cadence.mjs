// The page's cadence on the FM synth's run worker (leaf loRuJ5): the whole file opened as the bundled page opens it (or
// one Program, `--program`), `--keys` keys held, then `--frames` display frames at 60 Hz, each followed by the audio pull
// the device's ring would ask for. It times `liveframe` (the views drawn again as the run moves) apart from
// `liveaudiopull` (the sound), the split program-cost.mjs does not make. `--dump` lists one frame's patches.
// `node scripts/preview-cost/cadence.mjs [--wasm <path>] [--program <name>] [--keys N] [--frames N] [--dump]`; README.md.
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
const PROGRAM = arg("--program", "");
const KEYS = Number(arg("--keys", "6"));
const ROOT = fileURLToPath(new URL("../../examples/fm-synth/", import.meta.url));

function instance(bytes) {
  const box = { x: null };
  const inst = new WebAssembly.Instance(new WebAssembly.Module(bytes), coreImports(() => box.x));
  box.x = inst.exports;
  return makeCore(inst.exports);
}
const send = (core, op, ...args) => core.run(op, args).buf;

function only(entry, name) {
  const head = [], block = [];
  let inBlock = false;
  for (const line of entry.split("\n")) {
    if (line.startsWith("pub let ")) inBlock = line.slice(8).split(/\s/)[0] === name;
    else if (line === "" && inBlock) inBlock = false;
    if (inBlock) block.push(line);
    else if (line.startsWith("bench ") || line.startsWith("use ")) head.push(line);
  }
  return `${head.join("\n")}\n\n${block.join("\n")}\n`;
}
function opened(text) {
  const enc = new TextEncoder();
  const files = readdirSync(`${ROOT}packages/fm`)
    .filter((f) => f.endsWith(".bench") || f.endsWith(".json"))
    .map((f) => ({ path: f, bytes: enc.encode(readFileSync(`${ROOT}packages/fm/${f}`, "utf8")) }));
  return encodeOpen({ program: { name: "fm-synth.bench", text }, packages: [{ label: "fm", files }] });
}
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
function drain(runner, frame, made = []) {
  made.push(...patches(frame));
  let asks = requestsOf(frame).filter((r) => r.kind === REQUEST.MEASURE).map((r) => ({ r, frame }));
  for (let round = 0; asks.length && round < 40; round++) {
    const next = [];
    for (const { r, frame: f0 } of asks) {
      const answer = measure.answer(new Uint8Array(f0.blob.slice(r.a, r.a + r.b)));
      const buf = send(runner, "livemeasured", answer);
      if (!buf) continue;
      const f = readFrame(buf);
      made.push(...patches(f));
      next.push(...requestsOf(f).filter((q) => q.kind === REQUEST.MEASURE).map((q) => ({ r: q, frame: f })));
    }
    asks = next;
  }
}
const bytes = readFileSync(WASM);
const editor = instance(bytes);
const runner = instance(bytes);
send(editor, "init");
const full = readFileSync(`${ROOT}fm-synth.bench`, "utf8");
send(editor, "loadTexts", opened(PROGRAM ? only(full, PROGRAM) : full), 0);
const tick = readFrame(send(editor, "tick", 400));
const run = requestsOf(tick).find((r) => r.kind === REQUEST.RUN);
let t = performance.now();
const report = send(runner, "runjob", tick.blob.slice(run.a, run.a + run.b));
console.log(`runjob ${(performance.now() - t).toFixed(1)} ms`);
send(editor, "report", report);
const shown = readFrame(send(runner, "liveshow", 0));
const made = patches(shown);
const panels = made.filter((p) => p.op === OP.ATTR && p.s(1) === "class" && p.s(3).split(" ").includes("wb-panel")).map((p) => p.a[0]);
for (const host of panels) {
  const b = send(runner, "liveevent", encodeEvent({ node: host, target: host, kind: EVENT.RESIZE, boxW: 400, boxH: 600 }));
  if (b) drain(runner, readFrame(b), made);
}
console.log(`${panels.length} panels; frames on: ${requestsOf(shown).some((r) => r.kind === REQUEST.FRAMES)}`);
const ev = (node, kind, value = "") => encodeEvent({ node, target: node, kind, value });
send(runner, "liveevent", ev(0, EVENT.GESTURE));
for (let k = 0; k < KEYS; k++) send(runner, "liveevent", ev(0, EVENT.MIDI, JSON.stringify({ t: 0, bytes: [144, 48 + 3 * k, 100] })));

// the page's cadence: a display frame each 16.7 ms, and a pull of the blocks the ring lacks
const sum = (xs) => xs.reduce((a, b) => a + b, 0);
const stats = { frame: [], pull: [], frameBytes: [], patches: [] };
let ring = 0; // samples queued
const RATE = 44100;
let wall = 1000;
for (let i = 0; i < Number(arg("--frames", "300")); i++) {
  if (i % 300 === 299) console.log(`  at ${(i / 60).toFixed(0)} s: last 300 frames ${sum(stats.frame.slice(-300)).toFixed(0)} ms, pulls ${sum(stats.pull.slice(-240)).toFixed(0)} ms`);
  wall += 1000 / 60;
  t = performance.now();
  const fb = send(runner, "liveframe", wall);
  stats.frame.push(performance.now() - t);
  if (fb) {
    const f = readFrame(fb);
    stats.frameBytes.push(fb.byteLength);
    stats.patches.push(patches(f).length);
    if (i === 100 && process.argv.includes("--dump")) for (const p of patches(f)) console.log(Object.keys(OP).find((k) => OP[k] === p.op), p.a[0], p.a.length > 2 ? p.s(1)?.slice(0, 40) : "", p.a.length > 4 ? `${p.a[4]} bytes` : "");
    drain(runner, f);
  } else stats.frameBytes.push(0);
  ring = Math.max(0, ring - RATE / 60);
  const target = 8192;
  if (ring < target) {
    const n = Math.min(64, Math.ceil((target - ring) / 128));
    t = performance.now();
    const pb = send(runner, "liveaudiopull", n);
    stats.pull.push(performance.now() - t);
    if (pb) {
      const b = requestsOf(readFrame(pb)).find((r) => r.kind === REQUEST.AUDIO_BLOCKS);
      if (b) ring += b.d / 4 / Math.max(1, b.a);
    }
  }
}
const q = (xs, p) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length * p)];
console.log(`liveframe: median ${q(stats.frame, 0.5).toFixed(2)} p95 ${q(stats.frame, 0.95).toFixed(2)} max ${Math.max(...stats.frame).toFixed(2)} ms; total ${sum(stats.frame).toFixed(0)} ms over ${(stats.frame.length / 60).toFixed(0)} s`);
console.log(`liveaudiopull: n=${stats.pull.length} median ${q(stats.pull, 0.5).toFixed(2)} max ${Math.max(...stats.pull).toFixed(2)} ms; total ${sum(stats.pull).toFixed(0)} ms`);
console.log(`frame bytes median ${q(stats.frameBytes, 0.5)}, patches median ${q(stats.patches, 0.5)}`);
