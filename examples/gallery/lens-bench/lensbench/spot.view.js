import { esc, num, axes, legend, open, WAVE_COLORS, WAVE_NAMES, INK } from "./plot.js";

const W = 860;
const H = 400;
const SIZE = 240;

export function render(snapshot) {
  const st = snapshot.state;
  // one scale for all three squares so sizes compare: the largest spot or the Airy disk, whichever is bigger
  const reach = Math.max(...st.spots.map((p) => Math.hypot(p.x, p.y) * 1000), ...st.fields.map((f) => f.airy * 1.3), 5);
  const R = Math.ceil(reach * 1.1);
  let out = open(W, H);
  out += `<text x="${W / 2}" y="22" font-size="15" font-weight="bold" text-anchor="middle" fill="${INK}">Spot diagrams: where a grid of rays across the pupil lands</text>`;
  st.fields.forEach((f, fi) => {
    const left = 50 + fi * 270;
    const a = axes({ left, top: 62, width: SIZE, height: SIZE, xr: [-R, R], yr: [-R, R], xlabel: "micrometers", ylabel: "micrometers", title: `field ${num(f.frac, 1)}: ${num(f.deg, 1)} deg, ${num(f.h, 1)} mm` });
    out += a.svg;
    out += `<circle cx="${num(a.X(0))}" cy="${num(a.Y(0))}" r="${num(f.airy * SIZE / (2 * R))}" fill="none" stroke="#888" stroke-dasharray="4 3"/>`;
    for (const p of st.spots) {
      if (p.field !== fi) continue;
      out += `<circle cx="${num(a.X(p.x * 1000))}" cy="${num(a.Y(-p.y * 1000))}" r="2.2" fill="${WAVE_COLORS[p.wave]}" fill-opacity="0.75"/>`;
    }
    out += `<text x="${left + SIZE / 2}" y="${62 + SIZE + 46}" font-size="12" text-anchor="middle" fill="${INK}">RMS ${num(f.rms, 1)} um, largest ${num(f.geo, 1)} um</text>`;
    out += `<text x="${left + SIZE / 2}" y="${62 + SIZE + 62}" font-size="12" text-anchor="middle" fill="#555">${f.vign < 0.999 ? `${num((1 - f.vign) * 100, 0)}% of the beam is vignetted` : "no vignetting"}</text>`;
  });
  const used = [...new Set(st.spots.map((p) => p.wave))].sort().map((w) => [WAVE_COLORS[w], WAVE_NAMES[w]]);
  out += legend(used.length > 0 ? used : [[WAVE_COLORS[1], WAVE_NAMES[1]]], 50, H - 14);
  out += `<text x="${W - 50}" y="${H - 10}" font-size="11" text-anchor="end" fill="#555">${esc(`dashed circle: Airy disk radius ${num(st.fields.length > 0 ? st.fields[0].airy : 0, 1)} um (a perfect lens at f/${num(st.fnum, 2)}); image plane ${num(st.focus, 3)} mm from the paraxial focus`)}</text>`;
  return out + "</svg>";
}
