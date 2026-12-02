// A radix-2 FFT (the kit has none), with its own sine so the picture is the same everywhere.
import { sinRad, cosRad } from "./mathk.js";

const TWO_PI = 6.283185307179586;

// Magnitudes of bins 0 .. n/2 of a Hann-windowed block of n samples (n a power of two).
export function spectrum(samples) {
  const n = samples.length;
  const re = new Array(n);
  const im = new Array(n).fill(0);
  for (let i = 0; i < n; i++) re[i] = samples[i] * (0.5 - 0.5 * cosRad((TWO_PI * i) / n));
  for (let i = 1, j = 0; i < n; i++) {   // bit reversal
    let bit = n >> 1;
    for (; j & bit; bit >>= 1) j ^= bit;
    j ^= bit;
    if (i < j) { const t = re[i]; re[i] = re[j]; re[j] = t; }
  }
  for (let len = 2; len <= n; len <<= 1) {
    const angle = -TWO_PI / len;
    for (let i = 0; i < n; i += len) {
      for (let k = 0; k < len / 2; k++) {
        const wr = cosRad(angle * k), wi = sinRad(angle * k);
        const a = i + k, b = i + k + len / 2;
        const xr = re[b] * wr - im[b] * wi, xi = re[b] * wi + im[b] * wr;
        re[b] = re[a] - xr; im[b] = im[a] - xi;
        re[a] += xr; im[a] += xi;
      }
    }
  }
  const mags = [];
  for (let k = 0; k <= n / 2; k++) mags.push((2 * Math.sqrt(re[k] * re[k] + im[k] * im[k])) / (n * 0.5));
  return mags;
}
