// One vertical line where the beat is; the line is the Grip's handle. The rest of the view is empty and clear.
export function render(snapshot) {
  const g = snapshot.grips[0];
  const x = snapshot.state.beat;
  const handle = g ? ` wb-grip="${g.id}" wb-index="${g.index}"` : "";
  return `<svg><line${handle} x1="${x}" y1="0" x2="${x}" y2="1" stroke="#d1701d" stroke-width="6"/></svg>`;
}
