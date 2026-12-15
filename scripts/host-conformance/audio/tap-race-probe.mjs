// TLAd5y probe (scratch): the scheduler fallback under load, three observers at once.
//  A. the test's own tap (ScriptProcessor 256) - the capture under suspicion;
//  B. a worklet recorder (runs on the audio thread, copies each quantum, postMessage) - a main-thread stall cannot
//     make it lose a sample, only delay delivery;
//  C. a log of every buffer the product scheduled: its contents and its start time, read at start() call time.
// The product (web/audio.js) is untouched. Node compares: the scheduled buffers against the fed stream (the product's
// data path), the worklet tap against it (what actually played, race-free), and the ScriptProcessor tap against it
// (the test's capture). The product is not at fault (leaf TLAd5y, measured 2026-12-15): run it under load
// (`yes > /dev/null` x12 while the machine is busy) and the old capture fails while the worklet tap and the scheduled
// path hold. Run: node scripts/host-conformance/audio/tap-race-probe.mjs [runs]
import { writeFileSync } from "node:fs";
import { runPage } from "../engines.js";
import { pageHtml } from "../page.js";
import { FED } from "./page.js";
import { compareStream, fromBase64 } from "./analysis.js";

const runs = Number(process.argv[2] ?? 4);

const TAP_WORKLET = [
  "class WbTap extends AudioWorkletProcessor {",
  "  process(inputs, outputs) {",
  "    const inp = inputs[0];",
  "    if (inp && inp.length) {",
  "      const chans = [];",
  "      for (let c = 0; c < inp.length; c++) chans.push(inp[c].slice());",
  "      this.port.postMessage({ ch: chans });",
  "    }",
  "    const out = outputs[0];",
  "    if (out && out.length) for (let c = 0; c < out.length; c++) out[c].fill(0);",
  "    return true;",
  "  }",
  "}",
  'registerProcessor("wb-tap", WbTap);',
].join("\n");

function probeScript() {
  return String.raw`
const P = __FED__;
const RealContext = window.AudioContext || window.webkitAudioContext;
const captured = Array.from({ length: P.fed.channels }, () => []);
let spBuffers = 0;
const sched = [];
const said = [];
const workletSeen = Array.from({ length: P.fed.channels }, () => []);
let workletQuanta = 0;
let workletError = "";
let tapped = null;

const TAP_SRC = __TAPSRC__;

function TapContext(options) {
  const ctx = new RealContext(options);
  const gain = ctx.createGain();
  gain.channelCount = P.fed.channels;
  gain.channelCountMode = "explicit";
  gain.channelInterpretation = "discrete";
  const sp = ctx.createScriptProcessor(256, P.fed.channels, P.fed.channels);
  sp.onaudioprocess = (e) => {
    spBuffers++;
    for (let c = 0; c < P.fed.channels; c++) captured[c].push(new Float32Array(e.inputBuffer.getChannelData(c)));
  };
  gain.connect(sp);
  sp.connect(ctx.destination);
  // C: log every buffer the product schedules, at its start() call.
  const realCBS = ctx.createBufferSource.bind(ctx);
  ctx.createBufferSource = () => {
    const src = realCBS();
    const realStart = src.start.bind(src);
    src.start = (when) => {
      const b = src.buffer;
      const ch = [];
      for (let c = 0; c < b.numberOfChannels; c++) ch.push(Array.from(b.getChannelData(c)));
      sched.push({ when, now: ctx.currentTime, len: b.length, ch });
      realStart(when);
    };
    return src;
  };
  // B: a worklet recorder alongside the tap. It reads the same gain output; the product never sees it (the product's
  // AudioWorkletNode is withheld through env, and this module goes in through the real audioWorklet).
  const realWorklet = ctx.audioWorklet;
  void realWorklet.addModule("data:text/javascript," + encodeURIComponent(TAP_SRC)).then(() => {
    const node = new window.AudioWorkletNode(ctx, "wb-tap", { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [P.fed.channels], channelCount: P.fed.channels, channelCountMode: "explicit", channelInterpretation: "discrete" });
    node.port.onmessage = (e) => {
      workletQuanta++;
      const m = e.data;
      for (let c = 0; c < m.ch.length; c++) workletSeen[c].push(m.ch[c]);
    };
    gain.connect(node);
    node.connect(ctx.destination);
  }).catch((e) => { workletError = String(e && e.name) + ": " + String(e && e.message); });
  const worklet = ctx.audioWorklet;
  Object.defineProperty(ctx, "destination", { value: gain });
  Object.defineProperty(ctx, "audioWorklet", {
    value: worklet && {
      addModule: async (url) => { await worklet.addModule(url); said.push("module loaded: " + String(url).slice(0, 30)); },
    },
  });
  tapped = ctx;
  return ctx;
}

const env = {
  AudioContext: TapContext,
  AudioWorkletNode: undefined,
  Blob,
  URL,
  protocol: location.protocol,
  now: () => performance.now(),
  setTimer: (f, ms) => setTimeout(f, ms),
  clearTimer: (h) => clearTimeout(h),
  pull: async (n) => {
    for (let i = 0; i < n && next < sequence.length; i++, next++) audio.blocks(P.fed.channels, P.fed.block, sequence[next].slice());
  },
  underruns: () => {},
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
const t0 = performance.now();
const waitFor = (ms) => new Promise((r) => setTimeout(r, ms));
const lasts = (total / P.fed.rate) * 1000;
while (performance.now() - t0 < 1500 + lasts + 500) {
  await waitFor(50);
  if (tapped && tapped.state !== "running" && performance.now() - t0 > 1500) break;
  if (next >= sequence.length && captured[0].reduce((n, c) => n + c.length, 0) >= total + P.fed.rate * 0.5) break;
}
// grace: let the worklet's postMessages queued while the main thread was stalled arrive
await waitFor(800);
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
  rate: tapped ? tapped.sampleRate : null,
  state: tapped ? tapped.state : "no context",
  spBuffers,
  capturedSamples: captured[0].reduce((n, c) => n + c.length, 0),
  played: captured.map((c) => b64(flat(c))),
  workletQuanta,
  workletError,
  workletSamples: workletSeen[0].reduce((n, c) => n + c.length, 0),
  worklet: workletSeen.map((c) => b64(flat(c))),
  sched,
  fedB64: fed.map((c) => b64(c)),
  said,
}));
`;
}

const script = probeScript()
  .replace("__FED__", JSON.stringify({ fed: FED }))
  .replace("__TAPSRC__", JSON.stringify(TAP_WORKLET));
const html = pageHtml({ modules: ["audio.js"], script });

const flatOf = (chans) => {
  const n = chans.reduce((m, c) => m + c.length, 0);
  const out = new Float32Array(n);
  let at = 0;
  for (const c of chans) { out.set(c, at); at += c.length; }
  return out;
};

let captureFails = 0;
for (let run = 1; run <= runs; run++) {
  const got = await runPage("sleepy", { html }, { timeoutMs: 30000, flags: ["--autoplay-policy=no-user-gesture-required"] });
  if (got.failed) { console.log("run " + run + ": PAGE FAILED: " + got.text.slice(0, 400)); continue; }
  const a = JSON.parse(got.text);
  const fedCh = a.fedB64.map(fromBase64);
  const capCh = a.played.map(fromBase64);
  const wlkCh = a.worklet.map(fromBase64);
  const lines = ["run " + run + ": state " + a.state + " rate " + a.rate + "; sp buffers " + a.spBuffers + " (" + a.capturedSamples + " samples); worklet quanta " + a.workletQuanta + " (" + a.workletSamples + " samples)" + (a.workletError ? " ERROR " + a.workletError : "") + "; scheduled " + a.sched.length + " buffers"];

  // C: the product's own path - scheduled buffers concatenated must equal the fed stream, contiguously, never in the past.
  let schedOk = true;
  const joined = [0, 1].map((c) => flatOf(a.sched.map((s) => Float32Array.from(s.ch[c]))));
  for (let c = 0; c < 2; c++) {
    if (joined[c].length !== fedCh[c].length) { schedOk = false; lines.push("  sched ch" + c + ": " + joined[c].length + " samples scheduled, " + fedCh[c].length + " fed"); }
    else for (let i = 0; i < fedCh[c].length; i++) {
      if (Math.abs(joined[c][i] - fedCh[c][i]) > 1e-6) { schedOk = false; lines.push("  sched ch" + c + ": first content difference at " + i + " (" + joined[c][i] + " vs " + fedCh[c][i] + ")"); break; }
    }
  }
  let past = 0, gap = 0;
  for (let k = 1; k < a.sched.length; k++) {
    const prev = a.sched[k - 1];
    const want = prev.when + prev.len / 48000;
    if (Math.abs(a.sched[k].when - want) > 1e-9) { gap++; lines.push("  sched: buffer " + k + " starts at " + a.sched[k].when + ", contiguous would be " + want + " (gap " + (a.sched[k].when - want) + ")"); }
  }
  for (const s of a.sched) if (s.when < s.now - 1e-9) past++;
  lines.push("  scheduled path: " + (schedOk ? "content equals fed" : "CONTENT DIFFERS") + "; non-contiguous starts " + gap + "; started-in-past " + past + "; lead of first: " + (a.sched.length ? (a.sched[0].when - a.sched[0].now).toFixed(4) + " s" : "?"));

  // B: the race-free capture.
  if (wlkCh[0].length > 0) {
    const rw = compareStream(wlkCh[0], fedCh[0], { quantum: 1, block: FED.block, channel: 0 });
    const rw1 = compareStream(wlkCh[1], fedCh[1], { quantum: 1, block: FED.block, channel: 1 });
    lines.push("  worklet tap (cannot race): ch0 " + (rw.ok ? "OK (" + rw.compared + " equal, start " + rw.start + ")" : "FAIL: " + rw.why) + "; ch1 " + (rw1.ok ? "OK" : "FAIL: " + rw1.why));
  } else lines.push("  worklet tap: no samples" + (a.workletError ? " (" + a.workletError + ")" : ""));

  // A: the test's own capture.
  const r0 = compareStream(capCh[0], fedCh[0], { quantum: 1, block: FED.block, channel: 0 });
  const r1 = compareStream(capCh[1], fedCh[1], { quantum: 1, block: FED.block, channel: 1 });
  lines.push("  ScriptProcessor tap: ch0 " + (r0.ok ? "OK (" + r0.compared + " equal, start " + r0.start + ")" : "FAIL: " + r0.why) + "; ch1 " + (r1.ok ? "OK" : "FAIL: " + r1.why));
  if (!r0.ok || !r1.ok) {
    captureFails++;
    writeFileSync(new URL("./tap-race-failraw.json", import.meta.url), got.text);
    for (const [c, r] of [[0, r0], [1, r1]]) {
      if (r.ok) continue;
      const got0 = capCh[c];
      let dFound = null;
      for (let d = -4800; d <= 4800; d++) {
        let good = true;
        const end = Math.min(r.index + 2000, fedCh[c].length - Math.abs(d));
        for (let i = r.index; i < end; i++) {
          const j = i + d;
          if (j < 0 || j >= fedCh[c].length || Math.abs(got0[r.start + i] - fedCh[c][j]) > 1e-6) { good = false; break; }
        }
        if (good) { dFound = d; break; }
      }
      lines.push("  ch" + c + ": first diff at fed index " + r.index + " (block " + Math.floor(r.index / FED.block) + ", offset " + (r.index % FED.block) + "; capture pos " + (r.start + r.index) + "); tail shifted by d=" + dFound + (dFound !== null && dFound % 256 === 0 ? " (multiple of 256: " + dFound / 256 + " whole 256-sample ScriptProcessor buffers)" : ""));
      lines.push("  ch" + c + ": capture start " + r.start + " (start mod 256 = " + (r.start % 256) + "); diff index mod 256 = " + (r.index % 256) + "; (start+index) mod 256 = " + ((r.start + r.index) % 256));
    }
  }
  console.log(lines.join("\n"));
  if (a.said.length) console.log("  page said: " + JSON.stringify(a.said));
}
console.log("capture failures: " + captureFails + "/" + runs);
