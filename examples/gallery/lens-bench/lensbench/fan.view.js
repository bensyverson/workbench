import { esc, num, axes, line, range, legend, open, WAVE_COLORS, WAVE_NAMES, INK } from "./plot.js";

const FIELD_INDEX = { axis: 0, mid: 1, edge: 2 };
const W = 760;
const H = 440;

// One fan: pupil height across, error up, in micrometers; one curve per wavelength.
function panel(left, title, xlabel, curves, yr, xr) {
  const a = axes({ left, top: 70, width: 300, height: 290, xr, yr, xlabel, ylabel: "image-plane error (micrometers)", title });
  let s = a.svg;
  for (const c of curves) s += line(c.pts, a.X, a.Y, WAVE_COLORS[c.wave], 2);
  return s;
}

export function render(snapshot) {
  const st = snapshot.state;
  const um = (fans) => fans.map((c) => ({ wave: c.wave, pts: c.pts.map((p) => [p[0], p[1] * 1000]) }));
  const t = um(st.fanT);
  const sg = um(st.fanS);
  const all = [...t, ...sg].flatMap((c) => c.pts.map((p) => p[1]));
  const yr = range(all, [-10, 10]);
  const reach = Math.max(...[...t, ...sg].flatMap((c) => c.pts.map((p) => Math.abs(p[0]))), 1);
  const xr = [-reach * 1.05, reach * 1.05];
  const f = st.fields[FIELD_INDEX[st.field]];
  let out = open(W, H);
  const where = f === undefined ? "" : `field ${num(f.frac, 1)} of the sensor (image height ${num(f.h, 1)} mm, ${num(f.deg, 1)} deg)`;
  out += `<text x="${W / 2}" y="22" font-size="15" font-weight="bold" text-anchor="middle" fill="${INK}">Ray fans: where each ray lands, relative to the chief ray</text>`;
  out += `<text x="${W / 2}" y="40" font-size="12" text-anchor="middle" fill="#555">${esc(where)}; choose the field point in the controls</text>`;
  out += panel(70, "Tangential (in the drawing's plane)", "pupil height (mm)", t, yr, xr);
  out += panel(430, "Sagittal (across it)", "pupil height (mm)", sg, yr, xr);
  const used = st.fanT.map((c) => [WAVE_COLORS[c.wave], WAVE_NAMES[c.wave]]);
  out += legend(used, 70, H - 14);
  return out + "</svg>";
}
