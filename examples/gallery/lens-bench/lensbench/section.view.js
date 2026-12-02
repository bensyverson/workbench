import { esc, num, FIELD_COLORS, WAVE_COLORS } from "./plot.js";

const ARC_STEPS = 14;

// Points of surface s from one edge to the other, in frame units; dir 1 runs top to bottom on screen.
function arc(s, dir, sagOf) {
  const pts = [];
  for (let k = 0; k <= ARC_STEPS; k++) {
    const y = dir * (-s.semi + (2 * s.semi * k) / ARC_STEPS);
    pts.push(`${num(s.z + sagOf(s.r, y))},${num(y)}`);
  }
  return pts;
}

const sagOf = (r, y) => (r === 0 ? 0 : r - Math.sign(r) * Math.sqrt(Math.max(0, r * r - y * y)));

function elements(surfaces) {
  let out = "";
  for (let i = 0; i < surfaces.length - 1; i++) {
    const a = surfaces[i];
    if (a.glass === "air") continue;
    const poly = arc(a, 1, sagOf).concat(arc(surfaces[i + 1], -1, sagOf));
    const opacity = Math.min(0.75, Math.max(0.2, (a.nd - 1.3) * 1.1));
    out += `<polygon points="${poly.join(" ")}" fill="#9cc7ea" fill-opacity="${num(opacity)}" stroke="#2b5d85" stroke-width="1.2" vector-effect="non-scaling-stroke"/>`;
  }
  return out;
}

function stops(surfaces, fnum) {
  let out = "";
  for (const s of surfaces) {
    if (!s.stop) continue;
    out += `<line x1="${num(s.z)}" y1="${num(-s.rs)}" x2="${num(s.z)}" y2="${num(-s.semi - 3)}" stroke="#222" stroke-width="4" vector-effect="non-scaling-stroke"/>`;
    out += `<line x1="${num(s.z)}" y1="${num(s.rs)}" x2="${num(s.z)}" y2="${num(s.semi + 3)}" stroke="#222" stroke-width="4" vector-effect="non-scaling-stroke"/>`;
    out += `<text wb-at="${num(s.z)} ${num(-s.semi - 3)}" dy="-6" font-size="11" text-anchor="middle" fill="#222">stop f/${num(fnum, 1)}</text>`;
  }
  return out;
}

function rays(st) {
  let out = "";
  for (const r of st.rays) {
    const color = st.wave === "d" ? FIELD_COLORS[r.field] : WAVE_COLORS[r.wave];
    const pts = r.pts.map((p) => `${num(p[0])},${num(p[1])}`).join(" ");
    out += `<polyline points="${pts}" fill="none" stroke="${color}" stroke-width="1" stroke-opacity="${r.clipped ? 0.35 : 0.9}"${r.clipped ? ' stroke-dasharray="3 2"' : ""} vector-effect="non-scaling-stroke"/>`;
  }
  return out;
}

function sensor(st, ext) {
  const h = Math.min(st.sensorDiag / 2, ext.max[1] - 1);
  let out = `<line x1="${num(st.imgZ)}" y1="${num(-h)}" x2="${num(st.imgZ)}" y2="${num(h)}" stroke="#a33" stroke-width="3" vector-effect="non-scaling-stroke"/>`;
  for (const f of st.fields) {
    for (const sign of [-1, 1]) out += `<circle wb-at="${num(st.imgZ)} ${num(sign * f.h)}" r="2.5" fill="#a33"/>`;
  }
  out += `<text wb-at="${num(st.imgZ)} ${num(-h)}" dy="-6" font-size="11" text-anchor="middle" fill="#a33">image plane, sensor diagonal ${num(st.sensorDiag, 1)} mm</text>`;
  return out;
}

function grip(g) {
  const at = `wb-grip="${g.id}" wb-index="${g.index}" wb-at="${num(g.at[0])} ${num(g.at[1])}"`;
  const fade = g.disabled ? ' opacity="0.3"' : "";
  if (g.id === "size") return `<path ${at} d="M0 -5 L5 0 L0 5 L-5 0 Z" fill="#fff" stroke="#2c7fb8" stroke-width="2"${fade}/>`;
  if (g.id === "gap") return `<rect ${at} x="-4" y="-4" width="8" height="8" fill="#fff" stroke="#555" stroke-width="2"${fade}/>`;
  return `<circle ${at} r="5" fill="#fff" stroke="#c0392b" stroke-width="2"${fade}/>`;
}

function readout(st, ext) {
  const eflText = `EFL ${num(st.efl, 2)} mm   BFL ${num(st.bfl, 2)} mm   TTL ${num(st.ttl, 1)} mm   f/${num(st.fnum, 2)}   field ${num(st.fovD, 1)} deg`;
  let out = `<text wb-at="${num(ext.min[0])} ${num(ext.min[1])}" dx="6" dy="16" font-size="12" fill="#222">${esc(eflText)}</text>`;
  const note = st.error !== "" ? st.error : st.widest ? `f/${num(st.fnumReq, 1)} is wider than this lens opens: stopped down to f/${num(st.fnum, 2)}` : st.warnings.length > 0 ? st.warnings[0] : "";
  if (note !== "") out += `<text wb-at="${num(ext.min[0])} ${num(ext.min[1])}" dx="6" dy="32" font-size="12" fill="#b03a2e">${esc(note)}</text>`;
  return out;
}

export function render(snapshot) {
  const st = snapshot.state;
  const ext = snapshot.frame === null ? { min: [0, -50], max: [100, 50] } : snapshot.frame.extent;
  let out = "<svg>";
  out += `<line x1="${num(ext.min[0])}" y1="0" x2="${num(ext.max[0])}" y2="0" stroke="#999" stroke-width="1" stroke-dasharray="6 3" vector-effect="non-scaling-stroke"/>`;
  if (st.objDist > 0 && st.objDist <= -ext.min[0]) out += `<text wb-at="${num(-st.objDist)} 0" font-size="12" text-anchor="middle" fill="#444">object</text>`;
  out += elements(st.surfaces);
  out += stops(st.surfaces, st.fnum);
  out += rays(st);
  if (st.ok) out += sensor(st, ext);
  for (const g of snapshot.grips) out += grip(g);
  out += readout(st, ext);
  out += "</svg>";
  return out;
}
