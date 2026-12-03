const n = (v) => Number(v.toFixed(2));

export function render(snapshot) {
  const { state: s, params, grips } = snapshot;
  const { measure, height, margin } = params;
  const bars = s.words.filter((w) => w.page === 0).map((w) =>
    `<rect x="${n(margin + w.x)}" y="${n(margin + w.y + s.leadPt * 0.3)}" width="${n(w.w)}" height="${n(s.leadPt * 0.4)}" fill="#6b655b"/>`).join("");
  const handles = grips.map((g) =>
    `<circle wb-grip="${g.id}" wb-at="${n(g.at[0])} ${n(g.at[1])}" r="8" fill="#c4410c" stroke="#fff" stroke-width="2" style="cursor:${g.id === "measure" ? "ew-resize" : "ns-resize"}"/>`).join("");
  return `<svg>` +
    `<rect x="0" y="0" width="${n(measure + 2 * margin)}" height="${n(height + 2 * margin)}" fill="#fffdf8" stroke="#999" vector-effect="non-scaling-stroke"/>` +
    `<rect x="${margin}" y="${margin}" width="${measure}" height="${height}" fill="none" stroke="#c4410c" stroke-dasharray="4 3" vector-effect="non-scaling-stroke"/>` +
    bars +
    `<text wb-at="${margin} ${n(margin + height)}" dx="2" dy="-6" font-size="11" fill="#c4410c">${Math.round(measure)} × ${Math.round(height)} pt, page 1 of ${s.pages}</text>` +
    handles +
    `</svg>`;
}
