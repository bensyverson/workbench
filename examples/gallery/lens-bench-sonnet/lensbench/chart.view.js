const f = (x) => (Math.round(x * 100) / 100).toString();
const tick = (x) => (Math.abs(x) < 1e-9 ? "0" : Math.abs(x) >= 10 ? x.toFixed(0) : Math.abs(x) >= 1 ? x.toFixed(1) : x.toFixed(3));

const L = 80;
const R = 610;
const T = 50;
const B = 350;

export function render(snapshot) {
  const st = snapshot.state;
  const xs = (h) => L + ((h / st.hmax + 1) / 2) * (R - L);
  const ys = (y) => (T + B) / 2 - (y / st.ymax) * ((B - T) / 2);
  const poly = (pts, color) => `<polyline points="${pts.map((p) => `${f(xs(p[0]))},${f(ys(p[1]))}`).join(" ")}" fill="none" stroke="${color}" stroke-width="2"/>`;
  let out = '<svg viewBox="0 0 660 420" width="100%" height="100%" preserveAspectRatio="xMidYMid meet" font-family="sans-serif">';
  out += '<rect x="0" y="0" width="660" height="420" fill="#fff"/>';
  out += `<text x="${(L + R) / 2}" y="26" font-size="16" text-anchor="middle" fill="#222">${st.name}: transverse ray aberration at the paraxial focus</text>`;
  // gridlines and ticks
  for (const k of [-1, -0.5, 0, 0.5, 1]) {
    out += `<line x1="${f(xs(k * st.hmax))}" y1="${T}" x2="${f(xs(k * st.hmax))}" y2="${B}" stroke="#ddd" stroke-width="1"/>`;
    out += `<text x="${f(xs(k * st.hmax))}" y="${B + 18}" font-size="12" text-anchor="middle" fill="#444">${tick(k * st.hmax)}</text>`;
    out += `<line x1="${L}" y1="${f(ys(k * st.ymax))}" x2="${R}" y2="${f(ys(k * st.ymax))}" stroke="#ddd" stroke-width="1"/>`;
    out += `<text x="${L - 8}" y="${f(ys(k * st.ymax) + 4)}" font-size="12" text-anchor="end" fill="#444">${tick(k * st.ymax)}</text>`;
  }
  // axes
  out += `<line x1="${L}" y1="${B}" x2="${R}" y2="${B}" stroke="#222" stroke-width="1.5"/>`;
  out += `<line x1="${L}" y1="${T}" x2="${L}" y2="${B}" stroke="#222" stroke-width="1.5"/>`;
  out += `<line x1="${L}" y1="${f(ys(0))}" x2="${R}" y2="${f(ys(0))}" stroke="#888" stroke-width="1"/>`;
  out += `<text x="${(L + R) / 2}" y="${B + 42}" font-size="13" text-anchor="middle" fill="#222">pupil height (mm)</text>`;
  out += `<text x="22" y="${(T + B) / 2}" font-size="13" text-anchor="middle" fill="#222" transform="rotate(-90 22 ${(T + B) / 2})">transverse aberration (mm)</text>`;
  if (st.chart !== "field" && st.fanAxial.length > 0) out += poly(st.fanAxial, "#2a8a3a");
  if (st.chart !== "axial" && st.fanField.length > 0) out += poly(st.fanField, "#d2691e");
  // legend
  out += `<line x1="${L + 10}" y1="${B + 62}" x2="${L + 40}" y2="${B + 62}" stroke="#2a8a3a" stroke-width="2"/><text x="${L + 46}" y="${B + 66}" font-size="12" fill="#222">on axis</text>`;
  out += `<line x1="${L + 130}" y1="${B + 62}" x2="${L + 160}" y2="${B + 62}" stroke="#d2691e" stroke-width="2"/><text x="${L + 166}" y="${B + 66}" font-size="12" fill="#222">field ${f(st.fieldDeg)} deg</text>`;
  out += "</svg>";
  return out;
}
