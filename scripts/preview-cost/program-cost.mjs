// What a single Program's live run costs in the wasm (leaf vQIVVL): the FM synth (`examples/fm-synth` and its `fm`
// package) opened as the page opens it (the editor core and the run worker, two instances of one wb-wasm build), its
// panels sized and measured, then: the audio the run worker makes with N keys held (`liveaudiopull`, ms of work per
// second of audio), a Patch slider's previews (`liveevent` INPUT) and its commit (`liveevent` CHANGE_VALUE, its commits to
// the editor core, and the run job that takes the committed text: the in-place rebuild, a recompile on the compiled
// engine). The engine the run worker plays on is the build's: compiled since vQIVVL (`SessionRun::with_compiler`).
// `node scripts/preview-cost/program-cost.mjs [--wasm <path>] [--program <name>] [--keys N] [--n <previews>]`;
// README.md beside it.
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
const PROGRAM = arg("--program", "epiano");
const KEYS = Number(arg("--keys", "6"));
const N = Number(arg("--n", "10"));
const ROOT = fileURLToPath(new URL("../../examples/fm-synth/", import.meta.url));

function instance(bytes) {
  const box = { x: null };
  const inst = new WebAssembly.Instance(new WebAssembly.Module(bytes), coreImports(() => box.x));
  box.x = inst.exports;
  return makeCore(inst.exports);
}

const send = (core, op, ...args) => core.run(op, args).buf;
const median = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];

/** The entry cut to its header and the one Program `name` (the page plays the file's first Program). */
function only(entry, name) {
  const head = [], block = [];
  let inBlock = false;
  for (const line of entry.split("\n")) {
    if (line.startsWith("pub let ")) inBlock = line.slice(8).split(/\s/)[0] === name;
    else if (line === "" && inBlock) inBlock = false;
    if (inBlock) block.push(line);
    else if (line.startsWith("bench ") || line.startsWith("use ")) head.push(line);
  }
  if (!block.length) throw new Error(`fm-synth.bench has no Program ${name}`);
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

/** Answers the run worker's measure requests in `frame` and those its answers make; adds every patch to `made`. */
function drain(runner, frame, made = []) {
  made.push(...patches(frame));
  let asks = requestsOf(frame).filter((r) => r.kind === REQUEST.MEASURE).map((r) => ({ r, frame }));
  for (let round = 0; asks.length && round < 40; round++) {
    const next = [];
    for (const { r, frame: f0 } of asks) {
      const answer = measure.answer(new Uint8Array(f0.blob.slice(r.a, r.a + r.b)));
      const f = readFrame(send(runner, "livemeasured", answer));
      made.push(...patches(f));
      next.push(...requestsOf(f).filter((q) => q.kind === REQUEST.MEASURE).map((q) => ({ r: q, frame: f })));
    }
    asks = next;
  }
}

/** The editor core's run job, handed to the run worker; its report back to the editor core. ms of the run job. */
function runJob(editor, runner, now = 400) {
  const tick = readFrame(send(editor, "tick", now));
  const run = requestsOf(tick).find((r) => r.kind === REQUEST.RUN);
  if (!run) return null;
  const t = performance.now();
  const report = send(runner, "runjob", tick.blob.slice(run.a, run.a + run.b));
  const ms = performance.now() - t;
  send(editor, "report", report);
  return ms;
}

const ev = (node, kind, value = "") => encodeEvent({ node, target: node, kind, value });
const bytes = readFileSync(WASM);
const editor = instance(bytes);
const runner = instance(bytes);
send(editor, "init");
send(editor, "loadTexts", opened(only(readFileSync(`${ROOT}fm-synth.bench`, "utf8"), PROGRAM)), 0);
const openMs = runJob(editor, runner);
if (openMs === null) throw new Error("the editor core asked for no run");
const shown = readFrame(send(runner, "liveshow", 0));
const made = patches(shown);
const attr = (id, name) => made.findLast((p) => p.op === OP.ATTR && p.a[0] === id && p.s(1) === name)?.s(3);
const panels = made.filter((p) => p.op === OP.ATTR && p.s(1) === "class" && p.s(3).split(" ").includes("wb-panel")).map((p) => p.a[0]);
for (const host of panels) drain(runner, readFrame(send(runner, "liveevent", encodeEvent({ node: host, target: host, kind: EVENT.RESIZE, boxW: 400, boxH: 600 }))), made);
const ranges = made.filter((p) => p.op === OP.ATTR && p.s(1) === "type" && p.s(3) === "range").map((p) => p.a[0]);
console.log(`fm-synth ${PROGRAM}, ${WASM.split("/").slice(-2).join("/")}: opened in ${openMs.toFixed(1)} ms, ${ranges.length} sliders`);

send(runner, "liveevent", ev(0, EVENT.GESTURE));
for (let k = 0; k < KEYS; k++) send(runner, "liveevent", ev(0, EVENT.MIDI, JSON.stringify({ t: 0, bytes: [144, 48 + 3 * k, 100] })));
/** ms of work and seconds of audio for pulls of `blocks` blocks until `seconds` of audio are made. */
function audio(seconds) {
  let ms = 0, samples = 0, rate = 44100;
  while (samples < seconds * rate) {
    const t = performance.now();
    const f = readFrame(send(runner, "liveaudiopull", 16));
    ms += performance.now() - t;
    const b = requestsOf(f).find((r) => r.kind === REQUEST.AUDIO_BLOCKS);
    if (!b) throw new Error("the run made no audio");
    samples += b.d / 4 / Math.max(1, b.a);
  }
  return { ms, s: samples / rate };
}
audio(0.5); // the first blocks: the keys' attack, and the engine warming
for (let pass = 0; pass < 3; pass++) {
  const a = audio(2);
  console.log(`AUDIO ${KEYS} keys pass${pass}: ${(a.ms / a.s).toFixed(1)} ms of work per second of audio`);
}

// a Patch slider (`--slider K`, the K-th): a Patch row's slider has no aria-label, while a view's own (the scope's time,
// which writes no number of the text) has one
const patchSliders = ranges.filter((id) => !attr(id, "aria-label"));
const node = patchSliders[Number(arg("--slider", "0"))];
if (node === undefined) throw new Error("the page shows no slider");
const [lo, hi] = [Number(attr(node, "min") ?? 0), Number(attr(node, "max") ?? 1)];
const label = `Patch slider ${arg("--slider", "0")} (${lo}...${hi}, at ${made.findLast((p) => p.op === OP.PROP && p.a[0] === node && p.s(1) === "value")?.s(3)})`;
for (let pass = 0; pass < 2; pass++) {
  const times = [];
  for (let i = 0; i < N; i++) {
    const v = lo + ((hi - lo) * (i + 0.5)) / N;
    const t = performance.now();
    const f = readFrame(send(runner, "liveevent", ev(node, EVENT.INPUT, String(v))));
    times.push(performance.now() - t);
    drain(runner, f);
  }
  console.log(`PREVIEW "${label}" pass${pass}: event median ${median(times).toFixed(1)} ms, max ${Math.max(...times).toFixed(1)} ms`);
}
// the commit: the release, its edit to the editor core, and the run job that takes the committed text in place
const commits = [];
for (let i = 0; i < 3; i++) {
  const v = String(lo + ((hi - lo) * (i + 1)) / 5);
  send(runner, "liveevent", ev(node, EVENT.INPUT, v));
  const t = performance.now();
  const f = readFrame(send(runner, "liveevent", ev(node, EVENT.CHANGE_VALUE, v)));
  const release = performance.now() - t;
  if (!f.commits.length) throw new Error("the release made no edit");
  // as the page does (web/boot.js): the frame's commits go to the editor core untouched, one step of its history
  send(editor, "commit", f.commits, f.commitMoves, 10000 * (i + 1));
  // the editor core settles the committed text later: a run job, unless the run already holds that text
  const job = runJob(editor, runner, 10000 * (i + 1) + 5000);
  commits.push({ release, job });
}
for (const [i, c] of commits.entries()) console.log(`COMMIT ${i}: release ${c.release.toFixed(1)} ms, the committed text's run job ${c.job === null ? "none (the run holds it)" : `${c.job.toFixed(1)} ms`}`);
