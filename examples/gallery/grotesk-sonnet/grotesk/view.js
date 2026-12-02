const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

export function render(snapshot) {
  const s = snapshot.state;
  const line = (y, color) => `<line x1="-100" y1="${-y}" x2="4300" y2="${-y}" stroke="${color}" stroke-width="1" stroke-dasharray="4 4"/>`;
  const guides = line(0, "#888") + line(s.xHeight, "#bbb") + line(s.capHeight, "#bbb") + line(s.ascender, "#ddd") + line(s.descender, "#ddd");
  const paths = s.set.map((g) => `<path d="${esc(g.d)}" fill="#111" fill-rule="nonzero" stroke="none"/>`).join("");
  const handles = snapshot.grips.map((g) =>
    `<circle wb-grip="${esc(g.id)}" wb-index="${g.index}" wb-at="${g.at[0]} ${g.at[1]}" r="7" fill="#e5484d" stroke="#fff" stroke-width="2"><title>${esc(g.label || g.id)}</title></circle>`
  ).join("");
  return `<svg><rect x="-100" y="-1000" width="4400" height="1250" fill="#fafafa"/>${guides}${paths}${handles}</svg>`;
}
