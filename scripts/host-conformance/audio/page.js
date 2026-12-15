// The two pages of the audio test, each a self-contained HTML text whose script ends in `done(json)` (README.md of the driver).
//
// Fidelity: the page's real web/audio.js plays a sequence of blocks the page itself made, through a real AudioContext. The
// context's `destination` is replaced by a tap (a gain into a ScriptProcessor that records its input and plays nothing), so
// what the worklet, or the scheduled buffers, actually produced is captured, from the first sample the context ran for.
// Core: the real wasm core boots on the main thread as web/test/audio-boundary.test.mjs boots it in node, runs a fixture, and the page
// pulls blocks the way audio.js asks for them (`liveaudiopull`); the samples go back for the meter in node.

import { pageHtml } from "../page.js";

/** @typedef {"worklet" | "other-scheme" | "scheduler"} Variant */

/** What each fidelity variant exercises. */
export const VARIANTS = /** @type {const} */ ({
  worklet: "the worklet, its module from the URL scheme this page's origin takes first",
  "other-scheme": "the worklet, its module from the other scheme (the fallback the page would try if the first were refused)",
  scheduler: "scheduled buffers (the fallback when no worklet module loads)",
});

/** The fed sequence: two channels of different tones, a block size that is no multiple of the worklet's 128-sample quantum, and a total that ends inside a quantum. */
export const FED = { rate: 48000, channels: 2, block: 300, blocks: 157, hz: [440, 660], amp: [0.5, 0.25], phase: 0.3 };

/**
 * The fidelity page's script.
 * @param {{ variant: Variant, waitMs?: number, drop?: number }} spec `drop` plants a fault: the block of that number is never handed to audio.js
 * @returns {string}
 */
export function fidelityScript({ variant, waitMs = 1500, drop = -1 }) {
  return `
const P = ${JSON.stringify({ variant, fed: FED, waitMs, drop })};
const RealContext = window.AudioContext || window.webkitAudioContext;
const log = [];
const modules = [];
const captured = Array.from({ length: P.fed.channels }, () => []);
let under = 0;
const said = [];
let tapped = null;
let resumeError = "";
let tapError = "";
let tapReady = Promise.resolve();

// The tap's recorder: an AudioWorklet runs on the audio thread, copies each quantum it is handed and posts it back,
// so a main-thread stall can only delay its delivery, never lose a sample. A ScriptProcessorNode tap cannot make that
// promise: WebKit drops whole 256-sample buffers when the main thread is slow (leaf TLAd5y, measured under load), which
// reads as a corrupted stream in what the page played.
const TAP_SOURCE = [
  "class WbAudioTap extends AudioWorkletProcessor {",
  "  process(inputs, outputs) {",
  "    const inp = inputs[0];",
  "    if (inp && inp.length) {",
  "      const ch = [];",
  "      for (let c = 0; c < inp.length; c++) ch.push(inp[c].slice());",
  "      this.port.postMessage({ ch });",
  "    }",
  "    const out = outputs[0];",
  "    if (out && out.length) for (let c = 0; c < out.length; c++) out[c].fill(0);",
  "    return true;",
  "  }",
  "}",
  'registerProcessor("wb-audio-tap", WbAudioTap);',
].join("\\n");

function TapContext(options) {
  const ctx = new RealContext(options);
  const gain = ctx.createGain();
  gain.channelCount = P.fed.channels;
  gain.channelCountMode = "explicit";
  gain.channelInterpretation = "discrete";
  const worklet = ctx.audioWorklet;
  const realDestination = ctx.destination;
  // The recorder goes in through the real audioWorklet, not the wrapped one below: the product must see no module load
  // in the scheduler variant, and the tap is not part of the product's path.
  tapReady = worklet
    ? worklet
        .addModule("data:text/javascript," + encodeURIComponent(TAP_SOURCE))
        .then(() => {
          const tap = new window.AudioWorkletNode(ctx, "wb-audio-tap", {
            numberOfInputs: 1,
            numberOfOutputs: 1,
            outputChannelCount: [P.fed.channels],
            channelCount: P.fed.channels,
            channelCountMode: "explicit",
            channelInterpretation: "discrete",
          });
          tap.port.onmessage = (e) => {
            const m = e.data;
            for (let c = 0; c < m.ch.length; c++) captured[c].push(m.ch[c]);
          };
          gain.connect(tap);
          tap.connect(realDestination);
        })
        .catch((e) => {
          tapError = String(e && e.name) + ": " + String(e && e.message);
        })
    : Promise.resolve((tapError = "this browser has no audioWorklet: the tap cannot run"));
  const realResume = ctx.resume.bind(ctx);
  Object.defineProperty(ctx, "destination", { value: gain });
  Object.defineProperty(ctx, "audioWorklet", {
    value: worklet && {
      addModule: async (url) => {
        const scheme = String(url).split(":")[0];
        try {
          await worklet.addModule(url);
          modules.push({ scheme, ok: true });
        } catch (e) {
          modules.push({ scheme, ok: false, error: String(e && e.name) + ": " + String(e && e.message) });
          throw e;
        }
      },
    },
  });
  ctx.resume = () => realResume().catch((e) => { resumeError = String(e && e.name) + ": " + String(e && e.message); });
  tapped = ctx;
  return ctx;
}

const flipped = location.protocol === "file:" ? "https:" : "file:";
const env = {
  AudioContext: TapContext,
  AudioWorkletNode: P.variant === "scheduler" ? undefined : window.AudioWorkletNode,
  Blob,
  URL,
  protocol: P.variant === "other-scheme" ? flipped : location.protocol,
  now: () => performance.now(),
  setTimer: (f, ms) => setTimeout(f, ms),
  clearTimer: (h) => clearTimeout(h),
  pull: async (n) => {
    // No block is fed until the tap is connected, so the first sound can never precede the capture: a late tap would
    // start mid-tone, and the comparison would read the lead-in as the signal.
    await tapReady;
    for (let i = 0; i < n && next < sequence.length; i++, next++) if (next !== P.drop) audio.blocks(P.fed.channels, P.fed.block, sequence[next].slice());
  },
  underruns: (total) => { under = total; },
  say: (text) => said.push(text),
};

const total = P.fed.blocks * P.fed.block;
const fed = Array.from({ length: P.fed.channels }, (_, c) => {
  const x = new Float32Array(total);
  for (let i = 0; i < total; i++) x[i] = P.fed.amp[c] * Math.sin((2 * Math.PI * P.fed.hz[c] * i) / P.fed.rate + P.fed.phase);
  return x;
});
const sequence = [];
for (let b = 0; b < P.fed.blocks; b++) {
  const one = new Float32Array(P.fed.channels * P.fed.block);
  fed.forEach((ch, c) => one.set(ch.subarray(b * P.fed.block, (b + 1) * P.fed.block), c * P.fed.block));
  sequence.push(one);
}
let next = 0;
const audio = createAudio(env);

audio.format(P.fed.rate, P.fed.channels, P.fed.block);
audio.gesture();
const stateAtGesture = tapped ? tapped.state : "no context";
const t0 = performance.now();
const waitFor = (ms) => new Promise((r) => setTimeout(r, ms));
// run until every block was pulled, then for what they last and a margin (the device starts late); a context that never runs gives up
const lasts = (total / P.fed.rate) * 1000;
let runningAt = -1;
while (performance.now() - t0 < P.waitMs + lasts + 500) {
  await waitFor(50);
  if (tapped && tapped.state === "running" && runningAt < 0) runningAt = Math.round(performance.now() - t0);
  if (tapped && tapped.state !== "running" && performance.now() - t0 > P.waitMs) break;
  if (next >= sequence.length && captured[0].reduce((n, c) => n + c.length, 0) >= total + P.fed.rate * 0.5) break;
}
// A grace wait: WebKit stops rendering the graph once its sound is over (an AudioWorklet tap does not keep it going,
// as a ScriptProcessorNode would), so the capture ends at the sound's last quantum; give the tap's last postMessages,
// queued while the main thread was busy, time to arrive before the page answers.
await waitFor(300);
const flat = (chunks) => {
  const out = new Float32Array(chunks.reduce((n, c) => n + c.length, 0));
  let at = 0;
  for (const c of chunks) { out.set(c, at); at += c.length; }
  return out;
};
const b64 = (f) => {
  const bytes = new Uint8Array(f.buffer, f.byteOffset, f.byteLength);
  let s = "";
  for (let i = 0; i < bytes.length; i += 8192) s += String.fromCharCode.apply(null, bytes.subarray(i, i + 8192));
  return btoa(s);
};
done(JSON.stringify({
  ua: navigator.userAgent,
  variant: P.variant,
  protocol: location.protocol,
  hasWorklet: typeof window.AudioWorkletNode === "function",
  contextRate: tapped ? tapped.sampleRate : null,
  stateAtGesture,
  stateAfter: tapped ? tapped.state : "no context",
  runningAfterMs: runningAt,
  resumeError,
  modules,
  said,
  tapError,
  underruns: under,
  blocksFed: next,
  capturedSamples: captured[0].reduce((n, c) => n + c.length, 0),
  played: captured.map((c) => b64(flat(c))),
}));
`;
}

/**
 * The fidelity page.
 * @param {Variant} variant
 * @param {number} [drop] a block number to withhold from the page's audio (a planted fault)
 * @returns {string}
 */
export function fidelityPage(variant, drop = -1) {
  return pageHtml({ modules: ["audio.js"], script: fidelityScript({ variant, drop }) });
}

/**
 * The core page script (`wasmBase64` is the wasm gzipped, then base64): boot two instances of the wasm (the editor's and the run's), open the Program, let the editor settle
 * and give the run to the second, show the run's views (which tells it its audio format), give the events, and pull `blocks`
 * blocks in pulls of at most 16.
 * @param {{ wasmBase64: string, openBase64: string, events: string[], blocks: number }} spec
 * @returns {string}
 */
export function coreScript({ wasmBase64, openBase64, events, blocks }) {
  return `
const P = ${JSON.stringify({ openBase64, events, blocks })};
const unb64 = (s) => { const b = atob(s); const o = new Uint8Array(b.length); for (let i = 0; i < b.length; i++) o[i] = b.charCodeAt(i); return o; };
// the wasm travels gzipped: a 14 MB inline script takes WebKit tens of seconds to load, a 3 MB one does not
const wasm = new Uint8Array(await new Response(new Blob([unb64(${JSON.stringify(wasmBase64)})]).stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer());
async function instance() {
  const box = { x: null };
  const { instance } = await WebAssembly.instantiate(wasm, coreImports(() => box.x));
  box.x = instance.exports;
  return makeCore(instance.exports);
}
const send = (core, op, ...args) => core.run(op, args).buf;
const t0 = performance.now();
const editor = await instance();
const runner = await instance();
const bootMs = Math.round(performance.now() - t0);
send(editor, "init");
send(editor, "loadTexts", unb64(P.openBase64), 0);
const settled = readFrame(send(editor, "tick", 400));
const job = requestsOf(settled).find((q) => q.kind === REQUEST.RUN);
if (!job) throw new Error("the core asked for no run: the Program did not settle (requests " + requestsOf(settled).map((q) => q.kind).join(",") + ")");
const report = send(runner, "runjob", settled.blob.slice(job.a, job.a + job.b));
send(editor, "report", report);
const shown = readFrame(send(runner, "liveshow", 0));
const format = requestsOf(shown).find((q) => q.kind === REQUEST.AUDIO_FORMAT);
if (!format) throw new Error("the run told the page no audio format: it has no sound");
const fmt = { rate: format.a, channels: format.b, block: format.c };
send(runner, "liveevent", encodeEvent({ node: 0, target: 0, kind: EVENT.GESTURE }));
for (const e of P.events) send(runner, "liveevent", unb64(e));
const channels = Array.from({ length: fmt.channels }, () => []);
let pulled = 0;
const t1 = performance.now();
while (pulled < P.blocks) {
  const n = Math.min(16, P.blocks - pulled);
  const buf = send(runner, "liveaudiopull", n);
  const f = buf && readFrame(buf);
  const r = f && requestsOf(f).find((q) => q.kind === REQUEST.AUDIO_BLOCKS);
  if (!r) throw new Error("a pull of " + n + " blocks brought none (after " + pulled + ")");
  const bytes = f.blob.slice(r.c, r.c + r.d);
  const all = new Float32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4);
  const per = r.a * r.b;
  for (let at = 0; at + per <= all.length; at += per) {
    for (let c = 0; c < r.a; c++) channels[c].push(all.slice(at + c * r.b, at + (c + 1) * r.b));
    pulled++;
  }
}
const pullMs = Math.round(performance.now() - t1);
const flat = (chunks) => {
  const out = new Float32Array(chunks.reduce((n, c) => n + c.length, 0));
  let at = 0;
  for (const c of chunks) { out.set(c, at); at += c.length; }
  return out;
};
const b64 = (f) => {
  const bytes = new Uint8Array(f.buffer, f.byteOffset, f.byteLength);
  let s = "";
  for (let i = 0; i < bytes.length; i += 8192) s += String.fromCharCode.apply(null, bytes.subarray(i, i + 8192));
  return btoa(s);
};
done(JSON.stringify({ ua: navigator.userAgent, format: fmt, blocks: pulled, bootMs, pullMs, channels: channels.map((c) => b64(flat(c))) }));
`;
}

/**
 * The core page.
 * @param {{ wasmBase64: string, openBase64: string, events: string[], blocks: number }} spec
 * @returns {string}
 */
export function corePage(spec) {
  return pageHtml({ modules: ["abi.js", "compiled.js", "dom.js", "host.js"], script: coreScript(spec) });
}
