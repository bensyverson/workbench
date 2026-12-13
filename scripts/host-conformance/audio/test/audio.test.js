// The audio capability's pieces without a browser, a wasm build or a wb binary: the comparison of what was played with what
// went in, the meter that reads peak, RMS and pitch the way crates/wb-core/src/headless/meter.rs does, the audio row parser,
// and the page builders. The real thing is prerelease/audio.prerelease.js.
import assert from "node:assert/strict";
import { test } from "node:test";
import vm from "node:vm";
import { blocksOf, compareStream, fromBase64, meter, parseAudioRow, sine, toBase64, withinTolerance } from "../analysis.js";
import { corePage, coreScript, fidelityPage, fidelityScript } from "../page.js";
import { FIXTURES, openBytes } from "../fixtures.js";

const RATE = 48000;

test("a sine of known frequency and amplitude has the peak, RMS and pitch the meter reads (the headless drone's numbers)", () => {
  const x = sine({ rate: RATE, hz: 440, amp: 0.5, samples: RATE });
  const m = meter([x], RATE);
  assert.equal(m.samples, RATE);
  assert.ok(Math.abs(m.peakDb - -6.02) < 0.05, `peak ${m.peakDb}`);
  // a sine's RMS is its amplitude over root two: -9.03 dB at 0.5
  assert.ok(Math.abs(m.rmsDb - -9.03) < 0.05, `rms ${m.rmsDb}`);
  assert.ok(Math.abs((m.hz ?? NaN) - 440) < 0.5 && m.note === "A4", `${m.hz} ${m.note}`);
  assert.ok(Math.abs(m.cents ?? NaN) < 5);
});

test("two channels: the RMS is over all samples of both, the pitch reads their mean, silence has no pitch", () => {
  const x = sine({ rate: RATE, hz: 330, amp: 0.25, samples: 24000 });
  const m = meter([x, x], RATE);
  assert.ok(Math.abs(m.peakDb - -12.04) < 0.05, `peak ${m.peakDb}`);
  assert.ok(Math.abs(m.rmsDb - -15.05) < 0.05, `rms ${m.rmsDb}`);
  assert.ok(Math.abs((m.hz ?? NaN) - 330) < 0.5, `${m.hz}`);
  const quiet = meter([new Float32Array(4096)], RATE);
  assert.equal(quiet.peakDb, -120);
  assert.equal(quiet.hz, null);
  assert.equal(meter([new Float32Array(100).fill(0.5)], RATE).hz, null, "under 1024 samples has no pitch");
});

test("the pitch is parabola-refined between bins, as the meter's is: a tone off the note reads its cents", () => {
  const m = meter([sine({ rate: 44100, hz: 452, amp: 0.5, samples: 44100 })], 44100);
  assert.ok(Math.abs((m.hz ?? NaN) - 452) < 0.3, `${m.hz}`);
  assert.equal(m.note, "A4");
  assert.ok(Math.abs((m.cents ?? NaN) - 1200 * Math.log2(452 / 440)) < 2, `${m.cents}`);
});

/** A planted stream: `lead` zeros, then the samples, then `tail` zeros. @param {Float32Array} x @param {number} [lead] @param {number} [tail] */
function played(x, lead = 17, tail = 40) {
  const out = new Float32Array(lead + x.length + tail);
  out.set(x, lead);
  return out;
}

test("a stream played exactly as fed passes, and says where it began", () => {
  const x = sine({ rate: RATE, hz: 440, amp: 0.5, samples: 1000, phase: 0.3 });
  const r = compareStream(played(x), x, { quantum: 1 });
  assert.equal(r.ok, true, r.why);
  assert.equal(r.start, 17);
  assert.equal(r.compared, 1000);
});

test("a dropped block fails with the sample index it began at, in the input's numbering", () => {
  const x = sine({ rate: RATE, hz: 440, amp: 0.5, samples: 3000, phase: 0.3 });
  const gone = new Float32Array(x.length - 300);
  gone.set(x.subarray(0, 900));
  gone.set(x.subarray(1200), 900);
  const r = compareStream(played(gone), x, { quantum: 1, block: 300 });
  assert.equal(r.ok, false);
  assert.equal(r.index, 900);
  assert.equal(r.block, 3);
  assert.match(r.why, /sample 900 \(block 3, offset 0 in it\)/);
});

test("a missing first block fails at sample 0, a repeated block and a gap fail where they begin", () => {
  const x = sine({ rate: RATE, hz: 440, amp: 0.5, samples: 3000, phase: 0.3 });
  const first = compareStream(played(x.subarray(300)), x, { quantum: 1, block: 300 });
  assert.equal(first.ok, false);
  assert.equal(first.index, 0);
  const rep = new Float32Array(3300);
  rep.set(x.subarray(0, 600));
  rep.set(x.subarray(300, 3000), 600);
  const r = compareStream(played(rep), x, { quantum: 1, block: 300 });
  assert.equal(r.index, 600);
  const gap = Float32Array.from(x);
  gap.fill(0, 1500, 1520);
  const g = compareStream(played(gap), x, { quantum: 1, block: 300 });
  assert.equal(g.index, 1500);
  assert.match(g.why, /silence/);
});

test("the worklet plays whole quanta: the partial one left at the end is reported, not failed, and one extra sample fails", () => {
  const x = sine({ rate: RATE, hz: 440, amp: 0.5, samples: 1000, phase: 0.3 });
  const whole = Math.floor(1000 / 128) * 128;
  const r = compareStream(played(x.subarray(0, whole)), x, { quantum: 128 });
  assert.equal(r.ok, true, r.why);
  assert.equal(r.compared, whole);
  assert.equal(r.heldBack, 1000 - whole);
  const more = compareStream(played(x.subarray(0, whole + 5)), x, { quantum: 128 });
  assert.equal(more.ok, false);
  assert.match(more.why, /after the last sample fed/);
});

test("nothing played fails and says so", () => {
  const x = sine({ rate: RATE, hz: 440, amp: 0.5, samples: 100, phase: 0.3 });
  const r = compareStream(new Float32Array(500), x, { quantum: 1 });
  assert.equal(r.ok, false);
  assert.match(r.why, /nothing was played/);
});

test("a value off by more than float rounding fails; a rounding error passes", () => {
  const x = sine({ rate: RATE, hz: 440, amp: 0.5, samples: 500, phase: 0.3 });
  const near = played(x);
  near[17 + 250] += 1e-8;
  assert.equal(compareStream(near, x, { quantum: 1 }).ok, true);
  const far = played(x);
  far[17 + 250] += 1e-3;
  const r = compareStream(far, x, { quantum: 1 });
  assert.equal(r.index, 250);
});

test("base64 carries floats exactly", () => {
  const x = sine({ rate: RATE, hz: 123.4, amp: 0.7, samples: 333 });
  assert.deepEqual(Array.from(fromBase64(toBase64(x))), Array.from(x));
});

test("blocksOf cuts a sequence into fed blocks of `block` samples per channel, planar by block", () => {
  const ch = [Float32Array.from([1, 2, 3, 4]), Float32Array.from([5, 6, 7, 8])];
  const blocks = blocksOf(ch, 2);
  assert.equal(blocks.length, 2);
  assert.deepEqual(Array.from(blocks[0]), [1, 2, 5, 6]);
  assert.deepEqual(Array.from(blocks[1]), [3, 4, 7, 8]);
});

test("the audio row parses out of wb run --json, and the tolerance is the expect audio= kind (dB, cents)", () => {
  const out = [
    '{"command":"names","rows":[],"status":"ok"}',
    '{"command":"audio","line":2,"rows":[{"cents":1.386,"hz":440.35,"kind":"audio","note":"A4","peak_db":-3.47,"rms_db":-16.73,"samples":44032}],"status":"ok"}',
    '{"cascaded":0,"failed":0,"ok":2}',
  ].join("\n");
  const row = parseAudioRow(out);
  assert.deepEqual(row, { samples: 44032, peakDb: -3.47, rmsDb: -16.73, hz: 440.35, note: "A4", cents: 1.386 });
  assert.throws(() => parseAudioRow('{"command":"names","rows":[],"status":"ok"}'), /no audio row/);
  const tol = { db: 0.5, cents: 5 };
  const got = { samples: 44032, peakDb: -3.6, rmsDb: -16.6, hz: 440.0, note: "A4", cents: 0 };
  assert.deepEqual(withinTolerance(got, row, tol), []);
  const off = withinTolerance({ ...got, peakDb: -4.5, hz: 446 }, row, tol);
  assert.equal(off.length, 2);
  assert.match(off[0], /peak/);
  assert.match(off[1], /pitch/);
  assert.match(withinTolerance({ ...got, samples: 44000 }, row, tol)[0], /samples/);
});

test("the pages flatten to one valid script (no module's name clashes with another's), and the fixtures name their sound", () => {
  const spec = { wasmBase64: "AAAA", openBase64: "AAAA", events: [], blocks: 4 };
  for (const [name, html] of [["fidelity worklet", fidelityPage("worklet")], ["fidelity scheduler", fidelityPage("scheduler")], ["core", corePage(spec)]]) {
    const script = /<script>([\s\S]*)<\/script>/.exec(html)?.[1] ?? "";
    assert.doesNotThrow(() => new vm.Script(script), name);
  }
  assert.doesNotThrow(() => new vm.Script(`(async () => {${coreScript(spec)}})`));
  assert.doesNotThrow(() => new vm.Script(`(async () => {${fidelityScript({ variant: "other-scheme" })}})`));
  assert.ok(FIXTURES.length >= 2);
  assert.ok(FIXTURES.some((f) => f.name !== "fm-synth"), "one fixture is not the FM synth");
  for (const f of FIXTURES) {
    assert.match(f.script, /\naudio\n$/, f.name);
    assert.ok(openBytes(f).length > 100, f.name);
  }
});
