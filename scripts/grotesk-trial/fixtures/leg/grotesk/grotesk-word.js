// @ts-nocheck
// The typed word, set in the font: each letter's outline at its advance, a space for a letter the font lacks. Pure.

const SPACE = 300;

export function render(snapshot) {
  const { state } = snapshot;
  const by = new Map(state.glyphs.map((g) => [g.name, g]));
  let x = 40;
  const paths = [];
  for (const ch of state.word) {
    const g = by.get(ch);
    if (!g) { x += SPACE; continue; }
    paths.push(`<path d="${g.d}" transform="translate(${x} 190) scale(0.18 -0.18)" fill="#223"/>`);
    x += g.advance * 0.18;
  }
  const width = Math.max(400, x + 40);
  return `<svg width="${width}" height="240" style="background: #f6f4ee">
    ${paths.join("")}
  </svg>`;
}
