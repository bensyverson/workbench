// The typed text in the face, with its guides and one handle per face-level number. It decides nothing: the
// runtime placed every point (already scaled to fit), the view maps state to SVG.
const esc = (t) => String(t).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
const INK = "#1d1d1b", MISSING = "#c2362b", GUIDE = "#7d8fa6", PAPER = "#fbfaf6", HANDLE = "#d9480f";

export function render(snapshot) {
  const s = snapshot.state;
  const f = s.fit;
  const [x0, y0] = snapshot.frame.extent.min;
  const [x1, y1] = snapshot.frame.extent.max;
  const guides = [
    ["baseline", 0], ["x-height", s.face.xHeight], ["cap height", s.face.capHeight], ["ascender", s.face.ascender], ["descender", s.face.descender],
  ].map(([label, v]) =>
    `<line x1="${x0}" y1="${-v * f}" x2="${x1}" y2="${-v * f}" stroke="${GUIDE}" stroke-width="1" stroke-dasharray="${v === 0 ? "0" : "5 4"}" vector-effect="non-scaling-stroke"/>` +
    `<text wb-at="${x0} ${-v * f}" dx="4" dy="-4" font-size="11" fill="${GUIDE}">${label}</text>`).join("");
  const letters = s.line.map((it) => {
    const g = s.glyphs[it.g];
    return `<path d="${esc(g.d)}" transform="translate(${it.x * f} 0) scale(${f} ${-f})" fill="${it.missing ? MISSING : INK}" data-glyph="${esc(g.name)}"/>`;
  }).join("");
  const slant = s.dials.find((d) => d.label === "slant");
  const rake = slant ? `<line x1="${-170 * f}" y1="0" x2="${slant.x}" y2="${slant.y}" stroke="${HANDLE}" stroke-width="1" stroke-dasharray="3 3" vector-effect="non-scaling-stroke"/>` : "";
  const handles = snapshot.grips.map((g) => {
    const d = s.dials[g.index];
    const [x, y] = g.at;
    const fill = g.disabled ? "none" : HANDLE;
    return `<circle wb-grip="${esc(g.id)}" wb-index="${g.index}" wb-at="${x} ${y}" r="7" fill="${fill}" stroke="${HANDLE}" stroke-width="2"/>` +
      `<text wb-at="${x} ${y}" dx="${x > x1 - 500 ? -11 : 11}" dy="4" font-size="11" text-anchor="${x > x1 - 500 ? "end" : "start"}" fill="${HANDLE}">${esc(d ? d.label : g.id)}</text>`;
  }).join("");
  return `<svg><rect x="${x0}" y="${y0}" width="${x1 - x0}" height="${y1 - y0}" fill="${PAPER}"/>${guides}${rake}${letters}${handles}</svg>`;
}
