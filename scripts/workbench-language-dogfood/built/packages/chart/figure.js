// The bars, each with its number as a tooltip and a handle on its top.
export function render(snapshot) {
  const { state, grips } = snapshot;
  const half = 100 / Math.max(1, state.bars.length);
  const bars = state.bars.map((b) => `<rect x="${b.x - half}" y="${200 - b.value * 2}" width="${2 * half}" height="${b.value * 2}" fill="#1d6fd1"><title>${b.value}</title></rect>`).join("");
  const handles = grips.map((g) => `<circle wb-grip="${g.id}" wb-index="${g.index}" wb-at="${g.at[0]} ${g.at[1]}" r="6" fill="#fff" stroke="#223"/>`).join("");
  return `<svg><rect x="0" y="0" width="320" height="200" fill="#f6f4ee"/>${bars}${handles}</svg>`;
}
