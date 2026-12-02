// The Sound view: a player for the rendered phrase, the whole waveform with its notes, a zoomed
// window of a few cycles, and a spectrum at the probe time. All of it is drawn from the patch in
// the run's state; notes a person holds on the keyboard replace the phrase while they are down.
import { patchOfState } from "./patch.js";
import { renderAll } from "./render.js";
import { spectrum } from "./fft.js";
import { encodeWav, base64 } from "./wav.js";
import { noteHz, noteName } from "./pitch.js";

const W = 640, X0 = 36, PW = 590, FFT = 4096, DB_FLOOR = 90, HOLD = 1;
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
const f = (x) => Number(x).toFixed(1);

// What to draw: the held keys (as a chord held for HOLD s) or else the phrase.
export function notesOf(state) {
  const held = state.voices.filter((v) => v.held);
  if (held.length > 0) return { live: true, notes: held.map((v) => ({ note: v.note, velocity: v.velocity, start: 0, duration: HOLD })) };
  return { live: false, notes: state.phrase };
}

// Per-column [low, high] of samples[from, from + frames), at least one sample per column.
function columns(samples, from, frames, cols) {
  const out = [];
  for (let c = 0; c < cols; c++) {
    const i0 = from + Math.floor((c * frames) / cols);
    const i1 = Math.max(i0 + 1, from + Math.floor(((c + 1) * frames) / cols));
    let lo = 1, hi = -1;
    for (let i = i0; i < i1 && i < samples.length; i++) { if (samples[i] < lo) lo = samples[i]; if (samples[i] > hi) hi = samples[i]; }
    out.push(hi < lo ? [0, 0] : [lo, hi]);
  }
  return out;
}

const wavePath = (cols, y0, half) => cols.map(([lo, hi], c) => `M${X0 + (c * PW) / cols.length} ${f(y0 - hi * half)}V${f(y0 - lo * half + 0.5)}`).join("");

function ticks(span) {
  const step = [0.05, 0.1, 0.25, 0.5, 1, 2, 5].find((s) => span / s <= 10) ?? 5;
  const out = [];
  for (let t = 0; t <= span + 1e-9; t += step) out.push(t);
  return out;
}

function panel(y, h, label) {
  return `<rect x="${X0}" y="${y}" width="${PW}" height="${h}" fill="#0b0e13" stroke="#2b3442"/><text x="${X0 + 4}" y="${y + 11}" fill="#6b7a8f" font-size="10">${esc(label)}</text>`;
}

// Rendering a few seconds of audio takes tens of milliseconds, and the page and the checks call
// a view after every key and every drag, so the last few pictures are kept by what they draw.
// The result is a function of that key alone, so the view stays pure.
const kept = new Map();
const KEPT = 12;

export function render(snapshot) {
  const { state } = snapshot;
  if (!state || state.ops.length === 0) return `<div style="padding:12px;color:#9ab">no patch</div>`;
  const { live, notes } = notesOf(state);
  const key = JSON.stringify([state.name, state.settings, state.ops, state.envs, state.mods, notes]);
  if (!kept.has(key)) {
    if (kept.size >= KEPT) kept.delete(kept.keys().next().value);
    kept.set(key, draw(state, live, notes));
  }
  return kept.get(key);
}

function draw(state, live, notes) {
  const patch = patchOfState(state);
  const { samples, peak, clipped, rate, seconds, notes: sounding } = renderAll(patch, notes);
  const { probe, window: win, bits } = patch.settings;
  const total = samples.length;
  const probeAt = Math.min(probe, seconds);
  const dB = peak > 0 ? 20 * Math.log10(peak) : -Infinity;
  const url = `data:audio/wav;base64,${base64(encodeWav(samples, rate, bits))}`;

  // 1. the whole sound, with a bar for each note
  const ov = { y: 8, h: 110 };
  const xt = (t) => X0 + (t / seconds) * PW;
  let over = panel(ov.y, ov.h, `waveform, ${f(seconds)} s${live ? " (held keys)" : ""}`);
  over += `<path d="${wavePath(columns(samples, 0, total, PW), ov.y + 55, 45)}" stroke="#6fe3c1" stroke-width="1"/>`;
  sounding.forEach((n) => {
    over += `<rect x="${f(xt(n.start))}" y="${ov.y + ov.h - 8}" width="${f(Math.max(1, xt(n.start + n.duration) - xt(n.start)))}" height="5" fill="#e8c36a" opacity="0.8"/>`;
  });
  const winSec = (win / 1000);
  over += `<rect x="${f(xt(probeAt))}" y="${ov.y}" width="${f(Math.max(1, xt(Math.min(seconds, probeAt + winSec)) - xt(probeAt)))}" height="${ov.h}" fill="#e8836a" opacity="0.25"/>`;
  over += `<line x1="${f(xt(probeAt))}" x2="${f(xt(probeAt))}" y1="${ov.y}" y2="${ov.y + ov.h}" stroke="#e8836a"/>`;
  over += ticks(seconds).map((t) => `<text x="${f(xt(t))}" y="${ov.y + ov.h + 11}" fill="#6b7a8f" font-size="9" text-anchor="middle">${+t.toFixed(2)}s</text>`).join("");

  // 2. a few cycles at the probe
  const zm = { y: 142, h: 90 };
  const from = Math.min(total - 1, Math.round(probeAt * rate));
  const frames = Math.max(2, Math.min(total - from, Math.round(winSec * rate)));
  let zoom = panel(zm.y, zm.h, `zoom: ${f(win)} ms from ${probeAt.toFixed(3)} s`);
  zoom += `<line x1="${X0}" x2="${X0 + PW}" y1="${zm.y + 45}" y2="${zm.y + 45}" stroke="#2b3442"/>`;
  zoom += `<path d="${wavePath(columns(samples, from, frames, PW), zm.y + 45, 38)}" stroke="#6fe3c1"/>`;
  zoom += `<text x="${X0 - 4}" y="${zm.y + 14}" fill="#6b7a8f" font-size="9" text-anchor="end">+1</text><text x="${X0 - 4}" y="${zm.y + 84}" fill="#6b7a8f" font-size="9" text-anchor="end">-1</text>`;

  // 3. the spectrum there, up to the lower of Nyquist and 12 kHz
  const sp = { y: 262, h: 150 };
  const block = new Float64Array(FFT);
  for (let i = 0; i < FFT && from + i < total; i++) block[i] = samples[from + i];
  const mags = spectrum(block);
  const fmax = Math.min(rate / 2, 12000);
  const top = Math.min(mags.length - 1, Math.floor((fmax * FFT) / rate));
  const xf = (hz) => X0 + (hz / fmax) * PW;
  let line = "";
  for (let k = 1; k <= top; k++) {
    const db = Math.max(-DB_FLOOR, 20 * Math.log10(Math.max(mags[k], 1e-9)));
    line += `${k === 1 ? "M" : "L"}${f(xf((k * rate) / FFT))} ${f(sp.y + sp.h - ((db + DB_FLOOR) / DB_FLOOR) * (sp.h - 18))}`;
  }
  let spec = panel(sp.y, sp.h, `spectrum at ${probeAt.toFixed(3)} s (dB, 0 dB = full scale)`);
  spec += [20, 40, 60, 80].map((d) => {
    const y = sp.y + sp.h - ((DB_FLOOR - d) / DB_FLOOR) * (sp.h - 18);
    return `<line x1="${X0}" x2="${X0 + PW}" y1="${f(y)}" y2="${f(y)}" stroke="#1d2530"/><text x="${X0 - 4}" y="${f(y + 3)}" fill="#6b7a8f" font-size="9" text-anchor="end">-${d}</text>`;
  }).join("");
  spec += `<path d="${line}" stroke="#e8836a" stroke-width="1" fill="none"/>`;
  const sounding0 = sounding.filter((n) => n.start <= probeAt).pop() ?? sounding[0];
  const f0 = noteHz(sounding0.note);
  for (let k = 1; k * f0 <= fmax && k <= 60; k++) spec += `<line x1="${f(xf(k * f0))}" x2="${f(xf(k * f0))}" y1="${sp.y + sp.h - 5}" y2="${sp.y + sp.h}" stroke="#e8c36a"/>`;
  const step = fmax > 6000 ? 2000 : fmax > 2500 ? 1000 : 500;
  for (let hz = 0; hz <= fmax; hz += step) spec += `<text x="${f(xf(hz))}" y="${sp.y + sp.h + 11}" fill="#6b7a8f" font-size="9" text-anchor="middle">${hz >= 1000 ? `${hz / 1000}k` : hz}</text>`;
  spec += `<text x="${X0 + PW - 4}" y="${sp.y + 11}" fill="#e8c36a" font-size="10" text-anchor="end">ticks: harmonics of ${f(f0)} Hz (${noteName(sounding0.note)})</text>`;

  const clip = clipped > 0 ? `<span style="color:#e8836a">CLIP ${clipped} samples</span>` : `<span>no clipping</span>`;
  return `<div style="background:#14181f;color:#9ab;font-family:monospace;font-size:11px;padding:8px;border-radius:8px">
<div style="display:flex;gap:12px;align-items:center;flex-wrap:wrap;margin-bottom:6px">
<audio controls="controls" src="${url}" style="height:28px"></audio>
<a download="${esc(state.name)}.wav" href="${url}" style="color:#e8c36a">download .wav</a>
<span>${esc(state.name)} · ${rate} Hz · ${bits} bit · peak ${Number.isFinite(dB) ? f(dB) : "-inf"} dBFS</span>${clip}
</div>
<svg width="100%" viewBox="0 0 ${W} 430" font-family="monospace" font-size="10">${over}${zoom}${spec}</svg>
</div>`;
}
