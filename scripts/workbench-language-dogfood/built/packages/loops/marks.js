// One row per mark, with a handle on each mark. Only the handles take the pointer in a stack.
export function render(snapshot) {
  const { frame, grips } = snapshot;
  const [width, rows] = frame.extent.max;
  const lines = [];
  for (let y = 0; y <= rows; y += 1) lines.push(`<line x1="0" y1="${y}" x2="${width}" y2="${y}" stroke="#bbb" stroke-width="1"/>`);
  for (let x = 0; x <= width; x += 1) lines.push(`<line x1="${x}" y1="0" x2="${x}" y2="${rows}" stroke="#ddd" stroke-width="1"/>`);
  const handles = grips.map((g) => `<circle wb-grip="${g.id}" wb-index="${g.index}" wb-at="${g.at[0]} ${g.at[1]}" r="8" fill="#1d6fd1"/>`).join("");
  return `<svg><rect x="0" y="0" width="${width}" height="${rows}" fill="#f6f4ee"/>${lines.join("")}${handles}</svg>`;
}
