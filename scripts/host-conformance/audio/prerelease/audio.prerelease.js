// What the page plays, in each real browser, against what the core made. Two checks:
//
//  1. Fidelity. The page's real web/audio.js (its ring, its worklet module, its scheduled-buffer fallback) is fed a known
//     sequence of blocks through a real AudioContext whose destination is a tap, and what the context played must equal what
//     went in, sample for sample (a gap, a repeated or a missing block fails with the sample index). The context's state
//     after the gesture stand-in and which module scheme loaded are printed per browser.
//  2. Core agreement. The page boots the wasm core, plays a fixture, pulls its blocks, and the peak, RMS and strongest
//     partial of that window equal `wb run`'s `audio` row (meter.rs, ported to analysis.js) within the `expect audio=` kinds
//     of tolerance (0.5 dB, 5 cents).
//
// A passing tap is evidence about the worklet's logic, not about speakers: a headless browser may report a running context
// with no output device. Needs the sandbox off, a `wb` build (WB_BIN, or target/release/wb here or in the main checkout),
// the wasm-dev build `npm test` needs (or WB_WASM) and a browser; an absent one skips. Disagreements in known.js are
// printed, not failed; WB_AUDIO_STRICT=1 fails on them too. WB_AUDIO_DROP=<block> withholds that block from
// the page's audio (a planted fault, to see the fidelity check go red with the sample index; the product is unchanged).
import assert from "node:assert/strict";
import { test } from "node:test";
import { gzipSync } from "node:zlib";
import { DEFAULT_FLAGS } from "../../chromium.js";
import { forEachEngine } from "../../testing.js";
import { compareStream, fromBase64, meter, withinTolerance } from "../analysis.js";
import { FIXTURES, eventBytes, openBytes } from "../fixtures.js";
import { findWasm, findWb, headlessRow } from "../headless.js";
import { KNOWN } from "../known.js";
import { FED, VARIANTS, corePage, fidelityPage } from "../page.js";

const strict = process.env.WB_AUDIO_STRICT === "1";
const drop = process.env.WB_AUDIO_DROP === undefined ? -1 : Number(process.env.WB_AUDIO_DROP);
/** What `expect audio=` is asked within: dB for peak and RMS, cents for pitch. */
const TOLERANCE = { db: 0.5, cents: 5 };
/** Chrome starts a context with no user gesture only on this flag; WebKit (sleepy) has no flag, which is what the state line shows. */
const run = { flags: [...DEFAULT_FLAGS, "--autoplay-policy=no-user-gesture-required"], timeoutMs: 30000 };
/** An AudioWorklet plays whole quanta of this many samples. */
const QUANTUM = 128;

/**
 * Applies a record in known.js to a list of failures: a known failure is printed and passes, a record without its failure is stale.
 * @param {import("node:test").TestContext} t
 * @param {string} key
 * @param {string[]} failures
 */
function judge(t, key, failures) {
  const known = strict ? undefined : KNOWN.get(key);
  if (!known) {
    assert.equal(failures.length, 0, failures.join("\n"));
    return;
  }
  assert.ok(failures.length > 0, `the known record ${key} is stale (leaf ${known.leaf}: ${known.why}): the browser now agrees; delete it from known.js`);
  t.diagnostic(`known (${known.leaf}): ${known.why}\n  ${failures.join("\n  ")}`);
}

for (const variant of /** @type {(keyof typeof VARIANTS)[]} */ (Object.keys(VARIANTS))) {
  await forEachEngine(
    `the page plays what it was fed, sample for sample: ${VARIANTS[variant]}`,
    async (t, engine) => {
      const got = await engine.run({ html: fidelityPage(variant, drop) });
      assert.equal(got.failed, false, got.text);
      const a = JSON.parse(got.text);
      t.diagnostic(`${engine.label}: ${a.ua}`);
      t.diagnostic(
        `context after the gesture stand-in: ${a.stateAtGesture} at once, ${a.stateAfter} after ${a.runningAfterMs >= 0 ? `running at ${a.runningAfterMs} ms` : "the wait (never ran)"}; ` +
          `rate ${a.contextRate} Hz (asked ${FED.rate}); page ${a.protocol}; worklet ${a.hasWorklet ? "present" : "absent"}; resume ${a.resumeError || "ok"}`,
      );
      t.diagnostic(`modules ${JSON.stringify(a.modules)}; said ${JSON.stringify(a.said)}; underruns ${a.underruns}; blocks fed ${a.blocksFed} of ${FED.blocks}; samples captured ${a.capturedSamples}`);
      /** @type {string[]} */
      const failures = [];
      if (a.stateAfter !== "running") failures.push(`the context is ${a.stateAfter} after the gesture stand-in (${a.resumeError || "no resume error"}): nothing played`);
      else if (a.contextRate !== FED.rate) failures.push(`the context runs at ${a.contextRate} Hz, not the ${FED.rate} Hz the blocks were made at: the output is resampled and cannot equal the input`);
      else {
        const fed = Array.from({ length: FED.channels }, (_, c) => {
          const x = new Float32Array(FED.blocks * FED.block);
          for (let i = 0; i < x.length; i++) x[i] = Math.fround(FED.amp[c] * Math.sin((2 * Math.PI * FED.hz[c] * i) / FED.rate + FED.phase));
          return x;
        });
        const quantum = variant === "scheduler" ? 1 : QUANTUM;
        for (let c = 0; c < FED.channels; c++) {
          const played = fromBase64(a.played[c]);
          const input = fed[c];
          const r = compareStream(played, input, { quantum, block: FED.block, channel: c });
          if (!r.ok) failures.push(r.why);
          else t.diagnostic(`channel ${c}: ${r.compared} samples equal, first at capture sample ${r.start}${r.heldBack ? `, the last ${r.heldBack} (under one ${quantum}-sample quantum) stayed in the ring` : ""}`);
        }
        if (variant !== "scheduler" && !a.modules.some((/** @type {{ ok: boolean }} */ m) => m.ok)) failures.push(`no worklet module loaded (${JSON.stringify(a.modules)}): the scheduled-buffer fallback played, not the worklet`);
        if (variant === "scheduler" && a.modules.length > 0) failures.push(`a module was loaded in the scheduler variant: ${JSON.stringify(a.modules)}`);
        // the scheduler counts a late tick as an underrun, and the tap's ScriptProcessor shares the main thread with its timer: for
        // that variant the count is printed above, not held (the samples are what the browser played); the worklet counts in the audio thread
        if (a.underruns !== 0 && variant !== "scheduler") failures.push(`${a.underruns} underruns`);
        if (a.said.length > 0) failures.push(`the page said: ${a.said.join(" / ")}`);
      }
      judge(t, `fidelity/${variant}/${engine.name}`, failures);
    },
    { run },
  );
}

// The gesture rule, by itself: Chrome with its default autoplay policy keeps the context suspended until a real user gesture, and
// the page's `gesture()` stand-in cannot be one. Nothing is played then, which is the "no sound in the browser" bug; the state
// is printed, and the tap must have captured nothing while the context did not run.
await forEachEngine(
  "without the autoplay flag the context state is reported (Chrome's default policy keeps it suspended)",
  async (t, engine) => {
    const got = await engine.run({ html: fidelityPage("worklet") });
    assert.equal(got.failed, false, got.text);
    const a = JSON.parse(got.text);
    t.diagnostic(`${engine.label}: after the gesture stand-in the context is ${a.stateAfter}; ${a.capturedSamples} samples captured; page said ${JSON.stringify(a.said)}; console ${JSON.stringify(got.console.map((c) => c.text.slice(0, 120)))}`);
    if (a.stateAfter !== "running") assert.equal(a.capturedSamples, 0, "a context that is not running played samples");
  },
  { engines: ["chromium"], run: { flags: DEFAULT_FLAGS, timeoutMs: 30000 } },
);

const wb = findWb();
const wasm = await findWasm();
if (!wb || "missing" in wasm) {
  test("core agreement in the browsers", { skip: !wb ? "no wb binary: build one (cargo build --release -p wb-cli) or set WB_BIN" : /** @type {{ missing: string }} */ (wasm).missing }, () => {});
} else {
  const wasmBase64 = gzipSync(wasm.bytes, { level: 9 }).toString("base64");
  for (const fixture of FIXTURES) {
    const want = await headlessRow(wb, fixture);
    await forEachEngine(
      `the browser's ${fixture.name} equals wb run's audio row within ${TOLERANCE.db} dB and ${TOLERANCE.cents} cents`,
      async (t, engine) => {
        assert.equal(want.samples % fixture.format.block, 0, `wb run's window of ${want.samples} samples is not whole blocks of ${fixture.format.block}`);
        const blocks = want.samples / fixture.format.block;
        const got = await engine.run({ html: corePage({ wasmBase64, openBase64: Buffer.from(openBytes(fixture)).toString("base64"), events: eventBytes(fixture), blocks }) });
        assert.equal(got.failed, false, got.text);
        const a = JSON.parse(got.text);
        const channels = a.channels.map((/** @type {string} */ c) => fromBase64(c));
        const have = meter(channels, a.format.rate);
        const show = (/** @type {import("../analysis.js").AudioReading} */ r) => `${r.samples} samples, peak ${r.peakDb.toFixed(2)} dB, rms ${r.rmsDb.toFixed(2)} dB, ${r.hz === null ? "no pitch" : `${r.hz.toFixed(2)} Hz ${r.note} ${r.cents?.toFixed(1)} cents`}`;
        t.diagnostic(`${engine.label}: ${a.ua}`);
        t.diagnostic(`${fixture.name} (${fixture.why}); wasm ${wasm.path}; core booted in ${a.bootMs} ms, ${a.blocks} blocks pulled in ${a.pullMs} ms; format ${JSON.stringify(a.format)}`);
        t.diagnostic(`browser: ${show(have)}`);
        t.diagnostic(`wb run:  ${show(want)}`);
        /** @type {string[]} */
        const failures = [];
        if (JSON.stringify(a.format) !== JSON.stringify(fixture.format)) failures.push(`the run says it plays ${JSON.stringify(a.format)}, not ${JSON.stringify(fixture.format)}`);
        failures.push(...withinTolerance(have, want, TOLERANCE));
        judge(t, `core/${fixture.name}/${engine.name}`, failures);
      },
      { run },
    );
  }
}
