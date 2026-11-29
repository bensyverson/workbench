// The plate: a box in cells and one label at its center. Stacked by an edge that mirrors x, the box is mirrored with
// the frame (its notch moves to the other side) and the label still reads left to right: the shell flips it back.

export function render(snapshot) {
  const n = Number(snapshot.state.n);
  return `<svg>
    <path d="M0 0 H8 L10 1.5 V5 H0 Z" fill="#fffbe6" fill-opacity="0.9" stroke="#8a6d1c" stroke-width="1.5"/>
    <text id="tag-label" wb-at="5 2.5" dy="4" text-anchor="middle" font-size="12" font-family="system-ui, sans-serif" fill="#5a4712">gain ${n.toFixed(2)}</text>
  </svg>`;
}
