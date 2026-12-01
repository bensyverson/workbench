// @ts-nocheck
// Every glyph in a row, in font units (y flipped about a baseline at 800), with a handle per Grip. Pure.

export function render(snapshot) {
  const { state, grips } = snapshot;
  let x = 100;
  const paths = state.glyphs.map((g) => {
    const p = `<path d="${g.d}" transform="translate(${x} 800) scale(1 -1)" fill="#223" fill-rule="nonzero"/>`;
    x += g.advance;
    return p;
  }).join("");
  const handles = grips.map((g) => `<circle wb-grip="${g.id}" wb-index="${g.index}" wb-at="${g.at[0]} ${g.at[1]}" r="8" fill="${g.disabled ? "#bbb" : "#fff"}" stroke="#d1701d" stroke-width="2"><title>${g.label ?? g.id}</title></circle>`).join("");
  return `<svg style="font-family: system-ui, sans-serif">
    <rect x="0" y="0" width="3600" height="1000" fill="#f6f4ee"/>
    <line x1="0" y1="800" x2="3600" y2="800" stroke="#99a" stroke-width="1"/>
    <line x1="0" y1="${800 - state.xHeight}" x2="3600" y2="${800 - state.xHeight}" stroke="#bbc" stroke-width="1" stroke-dasharray="4 3"/>
    <line x1="200" y1="940" x2="600" y2="940" stroke="#99a" stroke-width="1"/>
    ${paths}
    ${handles}
  </svg>`;
}
