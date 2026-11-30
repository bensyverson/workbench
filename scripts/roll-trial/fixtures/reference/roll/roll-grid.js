// The grid: a rectangle per cell of the window (a click sends the cell), the playhead, and a handle per Grip at its
// note's end.

/** @param {any} snapshot */
export function render(snapshot) {
  const { state, grips } = snapshot;
  const cells = [];
  for (let c = 0; c < 16; c++) {
    for (let row = 0; row < 12; row++) {
      const beat = state.scroll + c;
      const on = state.notes.some((n) => n.pitch === row && beat >= n.start && beat < n.start + n.length);
      cells.push(`<rect x="${c}" y="${row}" width="1" height="1" fill="${on ? "#4a8" : "#fff"}" stroke="#ccc" wb-control="cell" wb-value='{"value":[${beat},${row}]}'/>`);
    }
  }
  const head = state.head - state.scroll;
  const handles = grips.map((g) => `<circle wb-grip="length" wb-index="${g.index}" wb-at="${g.at[0]} ${g.at[1]}" r="5"/>`).join("");
  return `<svg>${cells.join("")}<line x1="${head}" y1="0" x2="${head}" y2="12" stroke="#c33" stroke-width="2"/>${handles}</svg>`;
}
