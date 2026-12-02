import { num, axes, line, legend, open, FIELD_COLORS, INK } from "./plot.js";

const W = 760;
const H = 440;

export function render(snapshot) {
  const st = snapshot.state;
  const steps = st.diffraction.length;
  const at = (k) => (st.nuMax * k) / (steps - 1);
  const pts = (v) => v.map((m, k) => [at(k), m]);
  const a = axes({ left: 80, top: 56, width: 620, height: 300, xr: [0, st.nuMax], yr: [0, 1], xlabel: "spatial frequency (line pairs per mm)", ylabel: "modulation (contrast)", title: "MTF: geometric, times the diffraction limit", zeroLine: false });
  let out = open(W, H);
  out += a.svg;
  out += line(pts(st.diffraction), a.X, a.Y, "#999", 2, "6 4");
  for (const c of st.mtf) {
    const color = FIELD_COLORS[st.fields.findIndex((f) => f.frac === c.field)] ?? INK;
    out += line(pts(c.v), a.X, a.Y, color, 2, c.dir === 0 ? "" : "2 3");
  }
  out += legend(st.fields.map((f, fi) => [FIELD_COLORS[fi], `field ${num(f.frac, 1)}`]).concat([["#999", "diffraction limit"]]), 80, H - 40);
  out += `<text x="80" y="${H - 18}" font-size="11" fill="#555">solid: tangential, dotted: sagittal. Rays are traced at the focus shown; the diffraction factor is for a circular pupil at f/${num(st.fnum, 2)}, 588 nm. An estimate, not wave optics.</text>`;
  return out + "</svg>";
}
