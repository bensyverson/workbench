// The checker's own signal tools, independent of any leg: a direct DFT at one frequency, an FFT, Bessel functions of
// the first kind (the sideband amplitudes of phase modulation) and where a sideband lands.

/**
 * The amplitude of the sinusoid at `hz` in `x[start .. start + n)`, by a direct DFT with no window. Exact for a
 * steady tone whose period divides the window (a whole hertz over a window of `rate` samples).
 * @param {ArrayLike<number>} x @param {number} rate @param {number} hz @param {number} start @param {number} n
 */
export function amplitudeAt(x, rate, hz, start, n) {
  let re = 0;
  let im = 0;
  const w = (2 * Math.PI * hz) / rate;
  for (let i = 0; i < n; i++) {
    re += x[start + i] * Math.cos(w * i);
    im -= x[start + i] * Math.sin(w * i);
  }
  return (2 * Math.hypot(re, im)) / n;
}

/** In-place iterative radix-2 FFT. @param {Float64Array} re @param {Float64Array} im */
function fft(re, im) {
  const n = re.length;
  for (let i = 1, j = 0; i < n; i++) {
    let bit = n >> 1;
    for (; j & bit; bit >>= 1) j ^= bit;
    j ^= bit;
    if (i < j) { [re[i], re[j]] = [re[j], re[i]]; [im[i], im[j]] = [im[j], im[i]]; }
  }
  for (let len = 2; len <= n; len <<= 1) {
    const a = (-2 * Math.PI) / len;
    for (let i = 0; i < n; i += len) {
      for (let k = 0; k < len / 2; k++) {
        const wr = Math.cos(a * k);
        const wi = Math.sin(a * k);
        const ur = re[i + k];
        const ui = im[i + k];
        const vr = re[i + k + len / 2] * wr - im[i + k + len / 2] * wi;
        const vi = re[i + k + len / 2] * wi + im[i + k + len / 2] * wr;
        re[i + k] = ur + vr; im[i + k] = ui + vi;
        re[i + k + len / 2] = ur - vr; im[i + k + len / 2] = ui - vi;
      }
    }
  }
}

/**
 * The amplitude spectrum of a Hann-windowed block: `[{ hz, amp }]` for each local maximum at or above `floor`, in
 * rising frequency. `n` is a power of two; `amp` is the tone's amplitude (the window's coherent gain undone).
 * @param {ArrayLike<number>} x @param {number} rate @param {number} start @param {number} n @param {number} floor
 */
export function spectrumPeaks(x, rate, start, n, floor) {
  const bins = spectrumBins(x, rate, start, n);
  /** @type {Array<{ hz: number, amp: number }>} */
  const peaks = [];
  for (let k = 1; k < bins.length - 1; k++) {
    if (bins[k].amp >= floor && bins[k].amp >= bins[k - 1].amp && bins[k].amp > bins[k + 1].amp) peaks.push(bins[k]);
  }
  return peaks;
}

/** Every bin of the Hann-windowed spectrum, up to Nyquist: `[{ hz, amp }]`. @param {ArrayLike<number>} x @param {number} rate @param {number} start @param {number} n */
export function spectrumBins(x, rate, start, n) {
  const re = new Float64Array(n);
  const im = new Float64Array(n);
  for (let i = 0; i < n; i++) re[i] = (x[start + i] ?? 0) * (0.5 - 0.5 * Math.cos((2 * Math.PI * i) / n));
  fft(re, im);
  const gain = n / 4;
  return Array.from({ length: n / 2 }, (_, k) => ({ hz: (k * rate) / n, amp: Math.hypot(re[k], im[k]) / gain }));
}

/** J_k(x), the Bessel function of the first kind, by its power series (x is small here). @param {number} k @param {number} x */
export function besselJ(k, x) {
  const m = Math.abs(k);
  let term = 1;
  for (let i = 1; i <= m; i++) term *= x / 2 / i;
  let sum = term;
  for (let j = 1; j < 60; j++) { term *= -((x / 2) ** 2) / (j * (j + m)); sum += term; }
  return k < 0 && m % 2 === 1 ? -sum : sum;
}

/** The frequency of sideband `k` of a carrier at `center` modulated at `spacing`, folded to a positive frequency. @param {number} center @param {number} spacing @param {number} k */
export const lineOf = (center, spacing, k) => Math.abs(center + k * spacing);
