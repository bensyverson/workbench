// The checker's own signal tools, against closed forms: they are what every spectral rule leans on.
import { test } from "node:test";
import assert from "node:assert/strict";
import { amplitudeAt, spectrumPeaks, besselJ, lineOf } from "../checker/dsp.js";
import { parseWav } from "../checker/wav.js";

const RATE = 44100;
const tone = (/** @type {number} */ hz, /** @type {number} */ amp, /** @type {number} */ n = RATE) => Array.from({ length: n }, (_, i) => amp * Math.sin((2 * Math.PI * hz * i) / RATE));

test("amplitudeAt reads a tone's amplitude at a whole-hertz frequency over one second, and nothing at another", () => {
  const x = tone(440, 0.25);
  assert.ok(Math.abs(amplitudeAt(x, RATE, 440, 0, RATE) - 0.25) < 1e-9);
  assert.ok(amplitudeAt(x, RATE, 880, 0, RATE) < 1e-9);
  assert.ok(amplitudeAt(x, RATE, 439, 0, RATE) < 1e-9, "a hertz away is a whole bin away");
});

test("spectrumPeaks lists every line above a threshold, with its amplitude, from an FFT of a Hann window", () => {
  const a = tone(440, 0.5);
  const b = tone(1760, 0.1);
  const x = a.map((v, i) => v + b[i]);
  const peaks = spectrumPeaks(x, RATE, 0, 32768, 0.02);
  assert.deepEqual(peaks.map((p) => Math.round(p.hz / 10) * 10), [440, 1760]);
  assert.ok(Math.abs(peaks[0].amp - 0.5) < 0.03, `${peaks[0].amp}`);
  assert.ok(Math.abs(peaks[1].amp - 0.1) < 0.01);
});

test("besselJ matches the tabulated values at 1, and J(-k) = (-1)^k J(k)", () => {
  const want = [0.7651976866, 0.4400505857, 0.1149034849, 0.0195633540, 0.0024766389];
  want.forEach((w, k) => assert.ok(Math.abs(besselJ(k, 1) - w) < 1e-9, `J${k}`));
  assert.ok(Math.abs(besselJ(-1, 1) + besselJ(1, 1)) < 1e-12);
});

test("lineOf folds a sideband at a negative frequency back onto its mirror", () => {
  assert.equal(lineOf(440, 1320, -1), 880);
  assert.equal(lineOf(440, 1320, 2), 3080);
});

/** @param {number} frames @param {Partial<{ rate: number, bits: number, format: number, channels: number, riffSize: number, dataSize: number, magic: string }>} [o] */
function wavBytes(frames, o = {}) {
  const rate = o.rate ?? 8000;
  const channels = o.channels ?? 1;
  const bits = o.bits ?? 16;
  const dataSize = o.dataSize ?? frames * channels * (bits / 8);
  const bytes = new Uint8Array(44 + frames * channels * (bits / 8));
  const v = new DataView(bytes.buffer);
  const put = (/** @type {number} */ at, /** @type {string} */ s) => { for (let i = 0; i < s.length; i++) v.setUint8(at + i, s.charCodeAt(i)); };
  put(0, o.magic ?? "RIFF"); v.setUint32(4, o.riffSize ?? bytes.length - 8, true); put(8, "WAVE"); put(12, "fmt ");
  v.setUint32(16, 16, true); v.setUint16(20, o.format ?? 1, true); v.setUint16(22, channels, true); v.setUint32(24, rate, true);
  v.setUint32(28, rate * channels * (bits / 8), true); v.setUint16(32, channels * (bits / 8), true); v.setUint16(34, bits, true);
  put(36, "data"); v.setUint32(40, dataSize, true);
  for (let i = 0; 44 + i * 2 + 2 <= bytes.length; i++) v.setInt16(44 + i * 2, Math.round(10000 * Math.sin(i / 5)), true);
  return bytes;
}

test("parseWav reads a 16-bit PCM file and says what is wrong with a bad one", () => {
  const good = parseWav(wavBytes(800));
  assert.deepEqual([good.ok, good.rate, good.channels, good.bits, good.frames], [true, 8000, 1, 16, 800]);
  assert.equal(good.samples?.length, 800);
  assert.match(String(parseWav(wavBytes(800, { magic: "RIFX" })).problem), /RIFF/);
  assert.match(String(parseWav(wavBytes(800, { format: 3 })).problem), /PCM/);
  assert.match(String(parseWav(wavBytes(800, { riffSize: 99 })).problem), /RIFF size/);
  assert.match(String(parseWav(wavBytes(800, { dataSize: 4000 })).problem), /data/);
  assert.match(String(parseWav(wavBytes(800, { bits: 8 })).problem), /16/);
  assert.match(String(parseWav(new Uint8Array(10)).problem), /short/);
});
