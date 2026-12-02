const f2 = (x) => (Math.round(x * 100) / 100).toString();

function sagAt(r, y) {
  if (r === 0) return 0;
  const q = r * r - y * y;
  return r - Math.sign(r) * Math.sqrt(q > 0 ? q : 0);
}

function arc(s, dir) {
  const pts = [];
  const n = 12;
  for (let k = 0; k <= n; k++) {
    const y = dir * (-s.semi + (2 * s.semi * k) / n);
    pts.push(`${f2(s.z + sagAt(s.r, y))},${f2(y)}`);
  }
  return pts;
}

export function render(snapshot) {
  const st = snapshot.state;
  const surfaces = st.surfaces;
  let out = "<svg>";
  // optical axis
  const ext = snapshot.frame === null ? { min: [0, 0], max: [1, 1] } : snapshot.frame.extent;
  out += `<line x1="${ext.min[0]}" y1="0" x2="${ext.max[0]}" y2="0" stroke="#999" stroke-width="1" stroke-dasharray="6 3"/>`;
  // elements: a surface followed by glass
  for (let i = 0; i < surfaces.length - 1; i++) {
    const a = surfaces[i];
    const b = surfaces[i + 1];
    if (a.glass === "air") continue;
    const front = arc(a, 1);
    const back = arc(b, -1);
    out += `<polygon points="${front.concat(back).join(" ")}" fill="#cfe4f5" fill-opacity="0.6" stroke="#2b5d85" stroke-width="1.2"/>`;
  }
  // stop
  for (let i = 0; i < surfaces.length; i++) {
    const s = surfaces[i];
    if (!s.stop) continue;
    const open = s.stopSemi * st.stopScale;
    out += `<line x1="${f2(s.z)}" y1="${f2(-open)}" x2="${f2(s.z)}" y2="${f2(-s.semi - 4)}" stroke="#222" stroke-width="3"/>`;
    out += `<line x1="${f2(s.z)}" y1="${f2(open)}" x2="${f2(s.z)}" y2="${f2(s.semi + 4)}" stroke="#222" stroke-width="3"/>`;
    out += `<text wb-at="${f2(s.z)} ${f2(-s.semi - 4)}" dy="-6" font-size="11" text-anchor="middle" fill="#222">stop</text>`;
  }
  // image plane
  out += `<line x1="${f2(st.imageZ)}" y1="${f2(-st.imageHalf)}" x2="${f2(st.imageZ)}" y2="${f2(st.imageHalf)}" stroke="#a33" stroke-width="2.5"/>`;
  out += `<text wb-at="${f2(st.imageZ)} ${f2(-st.imageHalf)}" dy="-6" font-size="11" text-anchor="middle" fill="#a33">image plane</text>`;
  // rays
  for (const r of st.rays) {
    const pts = r.pts.map((p) => `${f2(p[0])},${f2(p[1])}`).join(" ");
    const color = r.field ? "#d2691e" : "#2a8a3a";
    out += `<polyline points="${pts}" fill="none" stroke="${color}" stroke-width="1" stroke-opacity="${r.clipped ? 0.35 : 0.9}"${r.clipped ? ' stroke-dasharray="3 2"' : ""}/>`;
  }
  // grips
  for (const g of snapshot.grips) {
    out += `<circle wb-grip="${g.id}" wb-index="${g.index}" wb-at="${f2(g.at[0])} ${f2(g.at[1])}" r="5" fill="#fff" stroke="#c00" stroke-width="2"/>`;
  }
  out += `<text wb-at="${f2(ext.min[0])} ${f2(ext.max[1])}" dx="4" dy="-6" font-size="12" fill="#222">EFL ${f2(st.efl)} mm  BFL ${f2(st.bfl)} mm  f/${f2(st.fnum)}</text>`;
  out += "</svg>";
  return out;
}
