// The ground: a rectangle in meters with a line every 20 m, and a mark per sample. Geometry is written once in the
// frame's units; each label is marked with its frame point (wb-at) and drawn around the origin in pixels. Pure, and
// it decides nothing: which samples are taken is the state's.

const LINE = 20;

export function render(snapshot) {
  const { state } = snapshot;
  const { width, height } = state;
  const lines = [];
  for (let x = LINE; x < width; x += LINE) lines.push(`<line x1="${x}" y1="0" x2="${x}" y2="${height}" stroke="#3d5a45" stroke-width="1"/>`);
  for (let y = LINE; y < height; y += LINE) lines.push(`<line x1="0" y1="${y}" x2="${width}" y2="${y}" stroke="#3d5a45" stroke-width="1"/>`);
  const marks = state.samples.map((x) => (x.taken
    ? `<circle wb-at="${x.x} ${x.y}" r="5" fill="none" stroke="#6f8a76" stroke-width="1.5" stroke-dasharray="3 3"/>`
    : `<circle wb-at="${x.x} ${x.y}" r="6" fill="#ffd27f" stroke="#2a3d2f" stroke-width="1.5"/><text wb-at="${x.x} ${x.y}" dy="-10" text-anchor="middle" font-size="11" fill="#e8f3ea">${x.worth}</text>`)).join("");
  return `<svg style="font-family: system-ui, sans-serif">
    <rect x="0" y="0" width="${width}" height="${height}" fill="#2a3d2f"/>
    ${lines.join("")}
    ${marks}
  </svg>`;
}
