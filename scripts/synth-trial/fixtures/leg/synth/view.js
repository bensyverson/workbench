// @ts-nocheck: a leg's files import the kit by bare name and are judged by the trial's checker, not by tsc.
// The sound view: the waveform and a spectrum (a windowed DFT of the same samples), as SVG. A pure function of the
// snapshot. The spectrum is 128 bins of a Hann-windowed 1,024-sample DFT, drawn on a log scale.

const W = 480;
const H = 120;
const BINS = 128;

/** @param {number[]} xs */
function spectrum(xs) {
  const n = xs.length;
  const out = [];
  for (let k = 0; k < BINS; k++) {
    let re = 0;
    let im = 0;
    for (let i = 0; i < n; i++) {
      const w = 0.5 - 0.5 * Math.cos((2 * Math.PI * i) / n);
      const a = (-2 * Math.PI * k * i) / n;
      re += xs[i] * w * Math.cos(a);
      im += xs[i] * w * Math.sin(a);
    }
    out.push((4 * Math.hypot(re, im)) / n);
  }
  return out;
}

/** @param {number[]} ys @param {(y: number) => number} at */
const line = (ys, at) => ys.map((y, i) => `${((i / Math.max(1, ys.length - 1)) * W).toFixed(1)},${at(y).toFixed(1)}`).join(" ");

/** @param {{ outputs?: { waveform?: number[] } }} snapshot */
export function render(snapshot) {
  const wave = Array.isArray(snapshot.outputs?.waveform) ? snapshot.outputs.waveform : [];
  const bins = wave.length ? spectrum(wave) : [];
  const db = (/** @type {number} */ a) => H - Math.max(0, Math.min(1, (20 * Math.log10(Math.max(a, 1e-6)) + 80) / 80)) * H;
  return `<div style="font:12px sans-serif">
<div>waveform</div>
<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}"><rect width="${W}" height="${H}" fill="none" stroke="gray"/><polyline fill="none" stroke="black" points="${line(wave.filter((_, i) => i % 4 === 0), (y) => H / 2 - (y * H) / 2.2)}"/></svg>
<div>spectrum</div>
<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}"><rect width="${W}" height="${H}" fill="none" stroke="gray"/><polyline fill="none" stroke="black" points="${line(bins, db)}"/></svg>
</div>`;
}
