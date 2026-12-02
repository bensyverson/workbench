import { esc, num, axes, line, range, legend, open, WAVE_COLORS, WAVE_NAMES, INK } from "./plot.js";

const W = 900;
const H = 440;

export function render(snapshot) {
  const st = snapshot.state;
  let out = open(W, H);
  out += `<text x="${W / 2}" y="22" font-size="15" font-weight="bold" text-anchor="middle" fill="${INK}">Aberrations: spherical, field curvature and distortion</text>`;
  // longitudinal spherical aberration: focus shift across, pupil height up
  const lsaX = range(st.lsa.flatMap((c) => c.pts.map((p) => p[0])), [0]);
  const maxH = Math.max(...st.lsa.flatMap((c) => c.pts.map((p) => p[1])), 1);
  const a = axes({ left: 60, top: 70, width: 230, height: 260, xr: lsaX, yr: [0, maxH * 1.05], xlabel: "focus shift (mm)", ylabel: "pupil height (mm)", title: "Spherical aberration" });
  out += a.svg;
  for (const c of st.lsa) out += line(c.pts, a.X, a.Y, WAVE_COLORS[c.wave], 2);
  // field curvature: focus shift across, image height up
  const ok = st.curv.filter((c) => c.ok);
  const hMax = Math.max(...ok.map((c) => c.h), 1);
  const curvX = range(ok.flatMap((c) => [c.t, c.s]), [0]);
  const b = axes({ left: 360, top: 70, width: 230, height: 260, xr: curvX, yr: [0, hMax * 1.05], xlabel: "focus shift (mm)", ylabel: "image height (mm)", title: "Field curvature" });
  out += b.svg;
  out += line(ok.map((c) => [c.t, c.h]), b.X, b.Y, "#d2691e", 2);
  out += line(ok.map((c) => [c.s, c.h]), b.X, b.Y, "#7b3fb8", 2, "2 3");
  // distortion: percent across, image height up
  const distX = range(ok.map((c) => c.dist), [0]);
  const d = axes({ left: 650, top: 70, width: 210, height: 260, xr: distX, yr: [0, hMax * 1.05], xlabel: "distortion (%)", ylabel: "image height (mm)", title: "Distortion" });
  out += d.svg;
  out += line(ok.map((c) => [c.dist, c.h]), d.X, d.Y, "#444", 2);
  out += legend(st.lsa.map((c) => [WAVE_COLORS[c.wave], WAVE_NAMES[c.wave]]), 60, H - 52);
  out += legend([["#d2691e", "tangential"], ["#7b3fb8", "sagittal (dotted)"]], 360, H - 52);
  const color = st.lsa.length > 1 ? `Axial color: the F (blue) focus is ${num(Math.abs(st.chroma), 3)} mm ${st.chroma > 0 ? "behind" : "in front of"} the C (red) focus. ` : "Switch to three wavelengths (F d C) in the controls to see axial color. ";
  out += `<text x="60" y="${H - 22}" font-size="12" fill="${INK}">${esc(color)}Focus shifts are measured from the d-line paraxial focus.</text>`;
  return out + "</svg>";
}
