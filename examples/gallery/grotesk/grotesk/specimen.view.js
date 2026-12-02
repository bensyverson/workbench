// The specimen: the whole character set and a pangram in lines, from the same numbers as the typed text.
const esc = (t) => String(t).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
const INK = "#1d1d1b", MISSING = "#c2362b", PAPER = "#fbfaf6", RULE = "#d5dae1";

export function render(snapshot) {
  const s = snapshot.state;
  const f = s.specFit;
  const [x0, y0] = snapshot.frame.extent.min;
  const [x1, y1] = snapshot.frame.extent.max;
  const rows = [...new Set(s.spec.map((it) => it.y))];
  const rules = rows.map((y) => `<line x1="${x0}" y1="${y}" x2="${x1}" y2="${y}" stroke="${RULE}" stroke-width="1" vector-effect="non-scaling-stroke"/>`).join("");
  const letters = s.spec.map((it) => {
    const g = s.glyphs[it.g];
    return `<path d="${esc(g.d)}" transform="translate(${100 + it.x * f} ${it.y}) scale(${f} ${-f})" fill="${it.missing ? MISSING : INK}"/>`;
  }).join("");
  return `<svg><rect x="${x0}" y="${y0}" width="${x1 - x0}" height="${y1 - y0}" fill="${PAPER}"/>${rules}${letters}</svg>`;
}
