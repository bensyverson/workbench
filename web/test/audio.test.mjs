// web/audio.js plays the blocks the run makes (leaf hWZ0LG): an AudioWorklet fed through a ring, started on the page's
// first gesture; the worklet's module from a blob: or a data: URL (a published artifact refuses data:, file:// refuses
// blob:); scheduled buffers when both are refused; underruns counted and handed to the page. The page knows no program:
// these tests drive it with fake browser parts.
import { test } from "node:test";
import assert from "node:assert/strict";
import { REQUEST, readFrame } from "../abi.js";
import { relayFromRun } from "../relay.js";
import { WORKLET_NAME, WORKLET_SOURCE, createAudio, ringSamples } from "../audio.js";

/** A fake browser: one context at a time, each recording what the page did to it. */
function browser({ forms = { blob: true, data: true }, protocol = "https:", noAudio = false } = {}) {
  const log = [];
  const made = [];
  class Port {
    constructor() { this.sent = []; this.onmessage = null; }
    postMessage(m, transfer) { this.sent.push(m); log.push(["post", m.idle !== undefined ? "idle" : "blocks"]); void transfer; }
  }
  class AudioContext {
    constructor(opts) {
      this.opts = opts; this.state = "suspended"; this.currentTime = 0; this.sampleRate = opts.sampleRate;
      this.destination = {}; this.closed = false;
      this.audioWorklet = {
        addModule: async (url) => {
          const form = url.startsWith("blob:") ? "blob" : "data";
          log.push(["addModule", form]);
          if (!forms[form]) throw new Error("refused");
        },
      };
      made.push(this);
    }
    async resume() { this.state = "running"; log.push(["resume"]); }
    async close() { this.closed = true; log.push(["close"]); }
    createBuffer(channels, length, rate) { return { channels, length, rate, data: Array.from({ length: channels }, () => new Float32Array(length)), getChannelData(i) { return this.data[i]; } }; }
    createBufferSource() { return { connect() {}, start: (t) => log.push(["start", t]), buffer: null }; }
  }
  class AudioWorkletNode {
    constructor(ctx, name, opts) { this.ctx = ctx; this.name = name; this.opts = opts; this.port = new Port(); log.push(["node", name, opts.outputChannelCount[0]]); made.push(this); }
    connect() { log.push(["connect"]); }
    disconnect() {}
  }
  const timers = [];
  const env = {
    AudioContext: noAudio ? undefined : AudioContext,
    AudioWorkletNode,
    Blob: class { constructor(parts, o) { this.parts = parts; this.type = o.type; } },
    URL: { createObjectURL: () => "blob:fake", revokeObjectURL() {} },
    protocol,
    setTimer: (fn, ms) => { timers.push([fn, ms]); return timers.length; },
    clearTimer() {},
  };
  return { env, log, made, timers, ctx: () => made.find((m) => m instanceof AudioContext), node: () => made.find((m) => m instanceof AudioWorkletNode) };
}

function page(opts = {}, more = {}) {
  const b = browser(opts);
  const pulls = [];
  const under = [];
  const said = [];
  let t = 0;
  const audio = createAudio({
    ...b.env,
    ...more,
    now: () => t,
    pull: async (n) => { pulls.push(n); await pulls.hook?.(n); },
    underruns: (total) => under.push(total),
    say: (m) => said.push(m),
  });
  return { b, audio, pulls, under, said, tick: (ms) => { t += ms; } };
}

const settle = () => new Promise((r) => setTimeout(r, 0));

test("nothing starts before the page's first gesture, and then the context opens at the Program's own rate", async () => {
  const p = page();
  p.audio.format(48000, 2, 256);
  assert.equal(p.b.ctx(), undefined, "an audio context before a gesture is refused by browsers");
  p.audio.gesture();
  assert.equal(p.b.ctx().opts.sampleRate, 48000);
  await settle();
  assert.ok(p.b.log.some((l) => l[0] === "resume"));
  assert.deepEqual(p.b.log.find((l) => l[0] === "node"), ["node", WORKLET_NAME, 2]);
});

test("a gesture before the format waits for it", async () => {
  const p = page();
  p.audio.gesture();
  assert.equal(p.b.ctx(), undefined);
  p.audio.format(44100, 1, 128);
  assert.equal(p.b.ctx().opts.sampleRate, 44100);
});

test("the worklet's module loads from a blob: URL in a page and from a data: URL from file://, each falling back to the other", async () => {
  const web = page({ forms: { blob: true, data: false }, protocol: "https:" });
  web.audio.format(48000, 1, 256);
  web.audio.gesture();
  await settle();
  assert.deepEqual(web.b.log.filter((l) => l[0] === "addModule"), [["addModule", "blob"]]);
  assert.ok(web.b.node(), "worklet running");

  const file = page({ forms: { blob: false, data: true }, protocol: "file:" });
  file.audio.format(48000, 1, 256);
  file.audio.gesture();
  await settle();
  assert.deepEqual(file.b.log.filter((l) => l[0] === "addModule"), [["addModule", "data"]]);
  assert.ok(file.b.node());

  const odd = page({ forms: { blob: false, data: true }, protocol: "https:" });
  odd.audio.format(48000, 1, 256);
  odd.audio.gesture();
  await settle();
  assert.deepEqual(odd.b.log.filter((l) => l[0] === "addModule"), [["addModule", "blob"], ["addModule", "data"]]);
});

test("when both module forms are refused the blocks play as scheduled buffers", async () => {
  const p = page({ forms: { blob: false, data: false } });
  p.audio.format(48000, 1, 256);
  p.audio.gesture();
  await settle();
  assert.equal(p.b.node(), undefined, "no worklet");
  p.audio.blocks(1, 256, new Float32Array(256 * 4).fill(0.25));
  p.b.timers.at(-1)?.[0]();
  assert.ok(p.b.log.some((l) => l[0] === "start"), "a buffer was scheduled");
});

test("the fallback counts no underrun for the first buffers, and still counts sound that runs out", async () => {
  const p = page({ forms: { blob: false, data: false } });
  p.audio.format(48000, 1, 256);
  p.audio.gesture();
  await settle();
  const ctx = p.b.ctx();
  // the harness's shape: the first tick runs before any block exists, and the pull it starts fills the queue after it
  p.pulls.hook = (n) => p.audio.blocks(1, 256, new Float32Array(256 * n).fill(0.25));
  ctx.currentTime = 0.025;
  p.b.timers.at(-1)?.[0]();
  await settle();
  assert.deepEqual(Array.from(p.pulls), [23], "the first tick asked for the blocks that fill the ring");
  ctx.currentTime = 0.05;
  p.b.timers.at(-1)?.[0]();
  assert.deepEqual(p.under, [], "the first buffer was not late: no sample was lost, so no underrun");
  assert.ok(p.b.log.some((l) => l[0] === "start"), "the first blocks were scheduled");
  // the queue runs dry and the pull brings nothing: the run is idle, its silence is expected
  p.pulls.hook = undefined;
  ctx.currentTime = 0.075;
  p.b.timers.at(-1)?.[0]();
  await settle();
  ctx.currentTime = 0.2;
  p.b.timers.at(-1)?.[0]();
  assert.deepEqual(p.under, [], "an idle run's scheduled sound running out is silence, not an underrun");
  // blocks arrive again: the sound that ran out is counted once, when it resumes
  p.audio.blocks(1, 256, new Float32Array(256 * 4).fill(0.25));
  ctx.currentTime = 0.225;
  p.b.timers.at(-1)?.[0]();
  assert.deepEqual(p.under, [1], "sound that ran out while the run was not idle counts when it resumes");
});

test("a ring below its depth pulls the blocks that fill it, one pull at a time, and a full ring pulls none", async () => {
  const p = page();
  p.audio.format(48000, 1, 256);
  p.audio.gesture();
  await settle();
  const node = p.b.node();
  const target = ringSamples(48000, 256);
  assert.equal(target, 8192, "170 ms at 48 kHz, held as a time");
  node.port.onmessage({ data: { fill: 0, under: 0 } });
  assert.deepEqual(p.pulls, [32]);
  node.port.onmessage({ data: { fill: 0, under: 0 } });
  assert.equal(p.pulls.length, 1, "a pull in flight is not asked twice");
  await settle();
  p.tick(100);
  node.port.onmessage({ data: { fill: target, under: 0 } });
  assert.equal(p.pulls.length, 1, "a full ring asks for nothing");
  node.port.onmessage({ data: { fill: target - 600, under: 0 } });
  assert.deepEqual(p.pulls.slice(1), [3], "three blocks of 256 refill 600 samples");
});

test("the ring is at least two blocks deep and scales with the rate", () => {
  assert.equal(ringSamples(48000, 4096), 8192);
  assert.equal(ringSamples(96000, 256), 16384);
  assert.ok(ringSamples(8000, 4096) >= 8192, "two blocks of 4096");
});

test("a shorter ring is a time too: the page's or the run's number, never below two blocks", async () => {
  assert.equal(ringSamples(48000, 800, 0.04), 1920, "40 ms at 48 kHz");
  assert.equal(ringSamples(48000, 800, 0.01), 1600, "two blocks of 800 at least");
  assert.equal(ringSamples(44100, 128, 0.04), 1764, "the same time at another rate");
  const p = page({}, { ringSeconds: 0.04 });
  p.audio.format(48000, 1, 800);
  p.audio.gesture();
  await settle();
  p.b.node().port.onmessage({ data: { fill: 0, under: 0 } });
  assert.deepEqual(p.pulls, [3], "a 1920-sample ring is three blocks of 800");
  const q = page();
  q.audio.format(48000, 1, 800, 0.04);
  q.audio.gesture();
  await settle();
  q.b.node().port.onmessage({ data: { fill: 0, under: 0 } });
  assert.deepEqual(q.pulls, [3], "a format that names its ring is the same");
});

test("blocks go to the worklet as one transferred message, and a pull that brought none says the run is idle", async () => {
  const p = page();
  p.audio.format(48000, 1, 256);
  p.audio.gesture();
  await settle();
  const node = p.b.node();
  node.port.onmessage({ data: { fill: 0, under: 0 } });
  p.audio.blocks(1, 256, new Float32Array(512));
  await settle();
  assert.equal(node.port.sent.at(-1).idle, undefined);
  assert.ok(node.port.sent.some((m) => m.channels === 1 && m.block === 256 && m.samples.length === 512));
  // the next pull brings nothing: the run is paused or stopped
  p.tick(100);
  node.port.onmessage({ data: { fill: 0, under: 0 } });
  await settle();
  assert.deepEqual(node.port.sent.at(-1), { idle: true });
});

test("the worklet's underruns reach the page as a running total", async () => {
  const p = page();
  p.audio.format(48000, 1, 256);
  p.audio.gesture();
  await settle();
  const node = p.b.node();
  node.port.onmessage({ data: { fill: 8192, under: 2 } });
  node.port.onmessage({ data: { fill: 8192, under: 2 } });
  node.port.onmessage({ data: { fill: 8192, under: 5 } });
  assert.deepEqual(p.under, [2, 5], "told when it changes");
});

test("no sound closes the output, a new format opens it again, and a browser with no audio says so once", async () => {
  const p = page();
  p.audio.gesture();
  p.audio.format(48000, 1, 256);
  await settle();
  p.audio.format(0, 0, 0);
  assert.ok(p.b.ctx().closed);
  p.audio.format(48000, 2, 128);
  assert.equal(p.b.made.filter((m) => m.opts?.sampleRate).length, 2);

  const none = page({ noAudio: true });
  none.audio.format(48000, 1, 256);
  none.audio.gesture();
  none.audio.gesture();
  assert.equal(none.said.length, 1);
  assert.match(none.said[0], /sound/i);
});

test("a format with the same rate and channels but another block keeps the output open", async () => {
  const p = page();
  p.audio.gesture();
  p.audio.format(48000, 1, 256);
  await settle();
  p.audio.format(48000, 1, 128);
  assert.equal(p.b.made.filter((m) => m.opts?.sampleRate).length, 1);
  assert.equal(p.b.ctx().closed, false);
});

// ---- the worklet's own code, run in a fake AudioWorkletGlobalScope ----

function processor() {
  let Klass;
  const scope = {
    AudioWorkletProcessor: class { constructor() { this.port = { posts: [], postMessage(m) { this.posts.push(m); }, onmessage: null }; } },
    registerProcessor: (name, k) => { assert.equal(name, WORKLET_NAME); Klass = k; },
    sampleRate: 48000,
  };
  new Function(...Object.keys(scope), WORKLET_SOURCE)(...Object.values(scope));
  const proc = new Klass();
  const quantum = () => [[new Float32Array(128), new Float32Array(128)]];
  return { proc, quantum };
}

test("the worklet plays queued samples in order, and silence with an underrun count when the ring runs dry", () => {
  const { proc, quantum } = processor();
  proc.port.onmessage({ data: { channels: 1, block: 128, samples: Float32Array.from({ length: 256 }, (_, i) => i + 1) } });
  const out1 = quantum();
  assert.equal(proc.process([], out1), true);
  assert.equal(out1[0][0][0], 1);
  assert.equal(out1[0][0][127], 128);
  assert.equal(out1[0][1][5], 6, "a mono block plays on both outputs");
  const out2 = quantum();
  proc.process([], out2);
  assert.equal(out2[0][0][0], 129);
  const dry = quantum();
  proc.process([], dry);
  assert.ok(dry[0][0].every((x) => x === 0));
  proc.process([], quantum());
  const posted = proc.port.posts.at(-1);
  assert.equal(posted.under, 2, "each dry quantum is counted");
});

test("an idle run's empty ring is silence and no underrun, and blocks arriving end the idle", () => {
  const { proc, quantum } = processor();
  proc.process([], quantum());
  assert.equal(proc.port.posts.at(-1)?.under ?? 0, 0, "before any block nothing is counted");
  proc.port.onmessage({ data: { channels: 1, block: 128, samples: new Float32Array(128).fill(0.5) } });
  proc.process([], quantum());
  proc.port.onmessage({ data: { idle: true } });
  for (let i = 0; i < 8; i++) proc.process([], quantum());
  assert.equal(proc.port.posts.at(-1).under, 0);
  proc.port.onmessage({ data: { channels: 1, block: 128, samples: new Float32Array(128).fill(0.5) } });
  proc.process([], quantum());
  proc.process([], quantum());
  assert.equal(proc.port.posts.at(-1).under, 1, "idle ended with the blocks: a dry ring counts again");
});

// ---- the relay and the generated reader ----

test("the relay hands the format and the blocks the run worker sent to the audio, the samples as f32", () => {
  const log = [];
  const to = { audio: { format: (...a) => log.push(["format", ...a]), blocks: (c, b, s) => log.push(["blocks", c, b, [...s]]) } };
  const samples = Float32Array.of(0.5, -0.25, 1, 0);
  const f = { blob: new Uint8Array(samples.buffer.slice(0)), str: () => "" };
  assert.equal(relayFromRun(f, { kind: REQUEST.AUDIO_FORMAT, a: 48000, b: 2, c: 256, d: 0, e: 0, f: 0 }, to), true);
  assert.equal(relayFromRun(f, { kind: REQUEST.AUDIO_BLOCKS, a: 2, b: 2, c: 0, d: 16, e: 0, f: 0 }, to), true);
  assert.deepEqual(log, [["format", 48000, 2, 256], ["blocks", 2, 2, [0.5, -0.25, 1, 0]]]);
  // a range outside the blob is dropped, not played as a short run
  assert.equal(relayFromRun(f, { kind: REQUEST.AUDIO_BLOCKS, a: 2, b: 2, c: 8, d: 64, e: 0, f: 0 }, to), true);
  assert.equal(log.length, 2);
  void readFrame;
});
