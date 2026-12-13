// What the audio test reads in node: the comparison of what the browser played with what was fed (sample for sample), the
// meter that reads peak, RMS and the strongest partial of a window the way crates/wb-core/src/headless/meter.rs does (the
// `audio` row of `wb run`), the parser of that row, and the tolerance between two rows. Shares nothing with the other
// capabilities. Samples cross the page boundary as base64 of little-endian f32.

/** The level a silent window reports, in dB (meter.rs `FLOOR_DB`). */
export const FLOOR_DB = -120;
/** Below this peak a window is silent (meter.rs `SILENT_DB`). */
const SILENT_DB = -90;
/** The samples one spectrum reads (meter.rs `SPECTRUM`) and the fewest a trailing part needs (`LEAST_SPECTRUM`). */
const SPECTRUM = 16384;
const LEAST_SPECTRUM = 1024;
/** The most two f32 samples may differ and still be the same sample: float rounding, not a different value. */
export const ROUNDING = 1e-6;

/** @typedef {{ samples: number, peakDb: number, rmsDb: number, hz: number | null, note: string | null, cents: number | null }} AudioReading */
/** @typedef {{ db: number, cents: number }} Tolerance */

/**
 * A sine as f32, the first sample nonzero when `phase` is.
 * @param {{ rate: number, hz: number, amp: number, samples: number, phase?: number }} spec
 */
export function sine({ rate, hz, amp, samples, phase = 0 }) {
  const out = new Float32Array(samples);
  for (let i = 0; i < samples; i++) out[i] = amp * Math.sin((2 * Math.PI * hz * i) / rate + phase);
  return out;
}

/** @param {Float32Array} x @returns {string} */
export function toBase64(x) {
  return Buffer.from(x.buffer, x.byteOffset, x.byteLength).toString("base64");
}

/** @param {string} text @returns {Float32Array} */
export function fromBase64(text) {
  const b = Buffer.from(text, "base64");
  return new Float32Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength));
}

/**
 * Channels cut into the blocks the core hands the page: each block `channels` lists of `block` samples, planar by block.
 * The last block is dropped if the channels do not fill it.
 * @param {Float32Array[]} channels
 * @param {number} block
 * @returns {Float32Array[]}
 */
export function blocksOf(channels, block) {
  const n = Math.floor(channels[0].length / block);
  const out = [];
  for (let b = 0; b < n; b++) {
    const one = new Float32Array(channels.length * block);
    channels.forEach((c, k) => one.set(c.subarray(b * block, (b + 1) * block), k * block));
    out.push(one);
  }
  return out;
}

/**
 * What a channel played against what was fed to it. The played stream is silence, then the samples, then silence: it begins at
 * the first nonzero sample, and from there must equal the input, sample for sample, through `quantum`-sized steps (an
 * AudioWorklet plays whole 128-sample quanta, so a part of one at the end stays in its ring: reported as `heldBack`).
 * The first difference fails with its sample index in the input's numbering.
 * @param {Float32Array} played
 * @param {Float32Array} fed
 * @param {{ quantum?: number, block?: number, tolerance?: number, channel?: number }} [options]
 * @returns {{ ok: boolean, start: number, compared: number, heldBack: number, index: number, block: number, why: string }}
 */
export function compareStream(played, fed, { quantum = 1, block = 0, tolerance = ROUNDING, channel = 0 } = {}) {
  if (Math.abs(fed[0]) <= tolerance) throw new Error("compareStream: the fed stream must begin with a nonzero sample, or its start cannot be found");
  const where = (/** @type {number} */ i) => (block > 0 ? `sample ${i} (block ${Math.floor(i / block)}, offset ${i % block} in it)` : `sample ${i}`);
  const playable = Math.floor(fed.length / quantum) * quantum;
  const result = (/** @type {Partial<ReturnType<typeof compareStream>>} */ r) => ({ ok: false, start: -1, compared: 0, heldBack: fed.length - playable, index: -1, block: -1, why: "", ...r });
  let start = 0;
  while (start < played.length && Math.abs(played[start]) <= tolerance) start++;
  if (start === played.length) return result({ why: `channel ${channel}: nothing was played (${played.length} samples captured, all silent)` });
  for (let i = 0; i < playable; i++) {
    const got = played[start + i];
    const want = fed[i];
    if (start + i >= played.length) {
      return result({ start, compared: i, index: i, block: block > 0 ? Math.floor(i / block) : -1, why: `channel ${channel}: the capture ended at ${where(i)}; ${playable - i} samples never arrived` });
    }
    if (!(Math.abs(got - want) <= tolerance)) {
      const gap = Math.abs(got) <= tolerance && Math.abs(want) > tolerance;
      const why = `channel ${channel}: ${where(i)} was ${got} where ${want} was fed${gap ? " (silence: a gap or an underrun)" : ""}`;
      return result({ start, compared: i, index: i, block: block > 0 ? Math.floor(i / block) : -1, why });
    }
  }
  for (let j = start + playable; j < played.length; j++) {
    if (Math.abs(played[j]) > tolerance) {
      return result({ start, compared: playable, index: j - start, why: `channel ${channel}: sound after the last sample fed, at ${where(j - start)} (${played[j]})` });
    }
  }
  return { ok: true, start, compared: playable, heldBack: fed.length - playable, index: -1, block: -1, why: "" };
}

/** A linear level in dB, floored. @param {number} x */
function db(x) {
  return x <= 0 ? FLOOR_DB : Math.max(20 * Math.log10(x), FLOOR_DB);
}

/** @param {Float32Array | number[]} chunk */
function chunkEnergy(chunk) {
  let e = 0;
  for (const x of chunk) e += x * x;
  return e / Math.max(chunk.length, 1);
}

/** In-place radix-2 FFT (meter.rs `fft`). @param {Float64Array} re @param {Float64Array} im */
function fft(re, im) {
  const n = re.length;
  for (let i = 1, j = 0; i < n; i++) {
    let bit = n >> 1;
    for (; j & bit; bit >>= 1) j ^= bit;
    j |= bit;
    if (i < j) {
      [re[i], re[j]] = [re[j], re[i]];
      [im[i], im[j]] = [im[j], im[i]];
    }
  }
  for (let len = 2; len <= n; len <<= 1) {
    const ang = (-2 * Math.PI) / len;
    const wr = Math.cos(ang);
    const wi = Math.sin(ang);
    for (let start = 0; start < n; start += len) {
      let cr = 1;
      let ci = 0;
      for (let k = 0; k < len / 2; k++) {
        const a = start + k;
        const b = a + len / 2;
        const tr = re[b] * cr - im[b] * ci;
        const ti = re[b] * ci + im[b] * cr;
        re[b] = re[a] - tr;
        im[b] = im[a] - ti;
        re[a] += tr;
        im[a] += ti;
        const next = cr * wr - ci * wi;
        ci = cr * wi + ci * wr;
        cr = next;
      }
    }
  }
}

/** The strongest partial of `samples` (meter.rs `strongest_partial`: Hann window, 16384-point FFT, parabola on log magnitudes). @param {Float32Array | number[]} samples @param {number} rate */
function strongestPartial(samples, rate) {
  const n = Math.min(samples.length, SPECTRUM);
  const re = new Float64Array(SPECTRUM);
  const im = new Float64Array(SPECTRUM);
  for (let i = 0; i < n; i++) re[i] = samples[i] * (0.5 - 0.5 * Math.cos((2 * Math.PI * i) / (Math.max(n, 2) - 1)));
  fft(re, im);
  const mag = Array.from({ length: SPECTRUM / 2 }, (_, k) => Math.hypot(re[k], im[k]));
  let k = 0;
  let m = 0;
  for (let i = 2; i < mag.length; i++) if (mag[i] > m) { k = i; m = mag[i]; }
  if (m <= 0 || k + 1 >= mag.length) return null;
  const a = Math.log(Math.max(mag[k - 1], 1e-30));
  const b = Math.log(mag[k]);
  const c = Math.log(Math.max(mag[k + 1], 1e-30));
  const denom = a - 2 * b + c;
  const shift = Math.abs(denom) < 1e-12 ? 0 : (0.5 * (a - c)) / denom;
  const hz = ((k + shift) * rate) / SPECTRUM;
  const NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
  const midi = 69 + 12 * Math.log2(hz / 440);
  const near = Math.round(midi);
  return { hz, note: `${NAMES[((near % 12) + 12) % 12]}${Math.floor(near / 12) - 1}`, cents: (midi - near) * 100 };
}

/**
 * Peak and RMS in dB and the strongest partial of a window of channels, as `wb run`'s `audio` row reads it (meter.rs): the peak
 * over all channels, the RMS over all samples of all of them (so a sine at amplitude a reads a over root two however many
 * channels), the pitch from the loudest 16384-sample chunk of the channels' mean.
 * @param {Float32Array[]} channels
 * @param {number} rate
 * @returns {AudioReading}
 */
export function meter(channels, rate) {
  const n = Math.min(...channels.map((c) => c.length));
  const c = Math.max(channels.length, 1);
  let peak = 0;
  let energy = 0;
  /** @type {number[]} */
  let chunk = [];
  /** @type {number[]} */
  let best = [];
  let bestEnergy = 0;
  for (let i = 0; i < n; i++) {
    let mix = 0;
    for (const ch of channels) {
      const x = ch[i];
      peak = Math.max(peak, Math.abs(x));
      energy += x * x;
      mix = Math.fround(mix + x);
    }
    chunk.push(Math.fround(mix / c));
    if (chunk.length === SPECTRUM) {
      const e = chunkEnergy(chunk);
      if (best.length === 0 || e > bestEnergy) { bestEnergy = e; best = chunk; }
      chunk = [];
    }
  }
  const tail = chunk.length >= LEAST_SPECTRUM ? chunkEnergy(chunk) : null;
  const useTail = tail !== null && (best.length === 0 || tail > bestEnergy);
  const source = useTail ? chunk : best;
  const loud = useTail ? /** @type {number} */ (tail) : bestEnergy;
  const pitch = source.length > 0 && db(Math.sqrt(loud)) > SILENT_DB ? strongestPartial(source, rate) : null;
  return {
    samples: n,
    peakDb: db(peak),
    rmsDb: db(Math.sqrt(energy / Math.max(n, 1)) / Math.sqrt(c)),
    hz: pitch?.hz ?? null,
    note: pitch?.note ?? null,
    cents: pitch?.cents ?? null,
  };
}

/**
 * The last audio row of `wb run --json`'s output.
 * @param {string} jsonLines
 * @returns {AudioReading}
 */
export function parseAudioRow(jsonLines) {
  /** @type {any} */
  let row = null;
  for (const line of jsonLines.split("\n")) {
    if (!line.startsWith("{")) continue;
    for (const r of JSON.parse(line).rows ?? []) if (r.kind === "audio") row = r;
  }
  if (!row) throw new Error("wb run printed no audio row");
  return { samples: row.samples, peakDb: row.peak_db, rmsDb: row.rms_db, hz: row.hz ?? null, note: row.note ?? null, cents: row.cents ?? null };
}

/**
 * How `got` differs from `want` beyond `tol` (the `expect audio=` kinds: dB for peak and RMS, cents for pitch); empty when it
 * does not. The sample counts must be equal: both read the same window.
 * @param {AudioReading} got
 * @param {AudioReading} want
 * @param {Tolerance} tol
 * @returns {string[]}
 */
export function withinTolerance(got, want, tol) {
  /** @type {string[]} */
  const off = [];
  if (got.samples !== want.samples) off.push(`samples: the browser read ${got.samples}, wb run ${want.samples} (not the same window)`);
  const level = (/** @type {string} */ name, /** @type {number} */ a, /** @type {number} */ b) => {
    if (!(Math.abs(a - b) <= tol.db)) off.push(`${name}: browser ${a.toFixed(2)} dB, wb run ${b.toFixed(2)} dB, off by ${(a - b).toFixed(2)} dB (within ${tol.db})`);
  };
  level("peak", got.peakDb, want.peakDb);
  level("rms", got.rmsDb, want.rmsDb);
  if (got.hz === null || want.hz === null) {
    if (got.hz !== want.hz) off.push(`pitch: browser ${got.hz === null ? "has none" : `${got.hz.toFixed(2)} Hz`}, wb run ${want.hz === null ? "has none" : `${want.hz.toFixed(2)} Hz`}`);
  } else {
    const cents = 1200 * Math.log2(got.hz / want.hz);
    if (!(Math.abs(cents) <= tol.cents)) off.push(`pitch: browser ${got.hz.toFixed(2)} Hz, wb run ${want.hz.toFixed(2)} Hz, off by ${cents.toFixed(2)} cents (within ${tol.cents})`);
  }
  return off;
}
