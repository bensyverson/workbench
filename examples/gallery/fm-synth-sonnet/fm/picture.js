// The picture of the sound: the phrase's waveform and a spectrum 50 ms into its first note,
// both rendered from the patch in the run's state, so a different patch draws a different picture.
import { patchOfState } from "./patch.js";
import { renderPatch } from "./synth.js";
import { spectrum } from "./fft.js";

const W = 640, H = 400, FFT = 4096, MAX_HZ = 8000, DB_RANGE = 80;
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");

export function render(snapshot) {
  const { state, params } = snapshot;
  if (!state || state.ops.length === 0 || state.phrase.length === 0) return `<svg width="100%" viewBox="0 0 ${W} 40"><text x="10" y="25" fill="#9ab">no patch</text></svg>`;
  const patch = patchOfState(state, params);
  const sr = patch.sampleRate;
  const first = state.phrase.reduce((a, b) => (b.start < a.start ? b : a));
  const w0 = Math.round((first.start + 0.05) * sr);
  const frames = Math.max(Math.round(0.5 * sr), w0 + FFT);
  const samples = renderPatch(patch, state.phrase, frames);

  // Waveform: one min/max column per pixel over the first half second.
  const span = Math.round(0.5 * sr), cols = 600;
  let wave = "";
  for (let c = 0; c < cols; c++) {
    let lo = 1, hi = -1;
    for (let i = Math.floor((c * span) / cols); i < Math.floor(((c + 1) * span) / cols); i++) {
      lo = Math.min(lo, samples[i]); hi = Math.max(hi, samples[i]);
    }
    if (hi < lo) continue;
    wave += `<line x1="${20 + c}" x2="${20 + c}" y1="${(110 - hi * 90).toFixed(1)}" y2="${(110 - lo * 90 + 0.5).toFixed(1)}"/>`;
  }

  // Spectrum: dB of each bin up to MAX_HZ.
  const mags = spectrum(samples.slice(w0, w0 + FFT));
  const top = Math.min(mags.length - 1, Math.floor((MAX_HZ * FFT) / sr));
  let bars = "";
  for (let k = 1; k <= top; k++) {
    const db = 20 * Math.log10(Math.max(mags[k], 1e-6));
    const h = Math.max(0, (db + DB_RANGE) / DB_RANGE) * 130;
    if (h > 0.5) bars += `<line x1="${(20 + (k / top) * 600).toFixed(1)}" x2="${(20 + (k / top) * 600).toFixed(1)}" y1="290" y2="${(290 - h).toFixed(1)}"/>`;
  }
  const algo = state.mods.length ? state.mods.map((m) => `${esc(m.from)} → ${esc(m.to)}`).join(", ") : "no modulation";
  const heard = state.ops.filter((o) => o.heard).map((o) => esc(o.name)).join(" + ");
  return `<svg width="100%" viewBox="0 0 ${W} ${H}" font-family="monospace" font-size="12">
<rect width="${W}" height="${H}" rx="10" fill="#14181f"/>
<text x="20" y="22" fill="#e8c36a" font-size="14">FM  ${esc(algo)}  ·  heard: ${heard}</text>
<rect x="20" y="30" width="600" height="160" fill="#0b0e13" stroke="#2b3442"/>
<g stroke="#6fe3c1" stroke-width="1">${wave}</g>
<text x="24" y="44" fill="#6b7a8f">waveform, first 0.5 s</text>
<rect x="20" y="195" width="600" height="150" fill="#0b0e13" stroke="#2b3442"/>
<g stroke="#e8836a" stroke-width="2" transform="translate(0,50)">${bars}</g>
<text x="24" y="209" fill="#6b7a8f">spectrum 0 to ${MAX_HZ} Hz, ${DB_RANGE} dB</text>
<text x="20" y="372" fill="#9ab">${state.ops.map((o) => `${esc(o.name)} ×${o.ratio} lvl ${o.level} fb ${o.feedback}`).join("   ")}</text>
</svg>`;
}
