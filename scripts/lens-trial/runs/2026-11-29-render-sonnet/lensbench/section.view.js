// The cross-section. Draws only what the state holds; coordinates are the section frame (mm, y down).
const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
const num = (v) => Number(v.toFixed(3));
const pts = (list) => list.map(([x, y]) => `${num(x)},${num(y)}`).join(" ");
const line = (x1, y1, x2, y2, color, width, extra) =>
  `<line x1="${num(x1)}" y1="${num(y1)}" x2="${num(x2)}" y2="${num(y2)}" stroke="${color}" stroke-width="${width}"${extra ?? ""}/>`;
const text = (x, y, dx, dy, anchor, body, size) =>
  `<text wb-at="${num(x)} ${num(y)}" dx="${dx}" dy="${dy}" text-anchor="${anchor}" font-size="${size ?? 11}" font-family="sans-serif" fill="currentColor">${esc(body)}</text>`;

export function render(snapshot) {
  const s = snapshot.state;
  const { min, max } = snapshot.frame.extent;
  const out = ["<svg>"];
  out.push(line(s.axis[0][0], s.axis[0][1], s.axis[1][0], s.axis[1][1], "#888", 1, ' stroke-dasharray="8 4 2 4"'));
  for (const e of s.elements)
    out.push(`<polygon points="${pts(e.outline)}" fill="#7fb8e8" fill-opacity="0.25" stroke="#3a6f9c" stroke-width="1.5"/>`);
  for (const r of s.rays) {
    const color = r.kind === "axis" ? "#d9480f" : "#2b8a3e";
    out.push(`<polyline points="${pts(r.points)}" fill="none" stroke="${color}" stroke-width="1" stroke-opacity="${r.reaches ? 0.9 : 0.35}"/>`);
  }
  const { z, opening, rim } = s.stop;
  for (const side of [-1, 1]) {
    out.push(line(z, side * opening, z, side * rim * 1.15, "currentColor", 4));
  }
  out.push(text(z, rim * 1.15, 0, 13, "middle", "stop"));
  if (s.image.shown) {
    out.push(line(s.image.z, -s.image.half, s.image.z, s.image.half, "#862e9c", 3));
    out.push(text(s.image.z, -s.image.half, 0, -5, "middle", "image plane"));
  }
  for (const e of s.elements) out.push(text(e.label[0], e.label[1], 0, e.below ? 9 : 0, "middle", e.glass, 10));
  const readout = s.afocal ? "afocal: no focal length" : `EFL ${s.efl.toFixed(2)} mm   BFL ${s.bfl.toFixed(2)} mm   f/${s.effective.toFixed(2)}`;
  out.push(text(min[0], min[1], 8, 16, "start", readout, 13));
  out.push(text(min[0], max[1], 8, -8, "start", `orange: on axis · green: ${s.field.toFixed(1)}° off axis · faint: blocked`));
  if (!s.afocal && !s.image.shown) out.push(text(max[0], min[1], -8, 16, "end", "no real image behind the lens"));
  snapshot.grips.forEach((g) => {
    const h = s.handles[g.index];
    const tip = h === undefined ? "" : `<title>surface ${h.surface}: radius ${h.radius.toFixed(1)} mm (drag sideways)</title>`;
    out.push(`<circle wb-grip="${g.id}" wb-index="${g.index}" wb-at="${num(g.at[0])} ${num(g.at[1])}" r="5" fill="#fff" stroke="#1c4f7a" stroke-width="2" style="cursor: ew-resize">${tip}</circle>`);
  });
  out.push("</svg>");
  return out.join("");
}
