// The bench: lenses in bench units, written once; each label and handle is marked with its frame point (wb-at) and
// drawn around the origin in pixels, so it reads the same at any size. The kit's shell lands them and turns a drag of
// a handle into wb-grip. Pure, and it decides nothing: every number here is the snapshot's.

const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

export function render(snapshot) {
  const { state, grips, params, reads } = snapshot;
  const { min, max } = snapshot.frame?.extent ?? { min: [0, 0], max: [100, 100] };
  const [w, h] = [max[0] - min[0], max[1] - min[1]];
  const axis = min[1] + h / 2;
  // the focus is a param from 0 to 10 along the bench's axis; a Program without it has no mark
  const focus = typeof params.focus === "number" ? min[0] + (params.focus / 10) * w : null;
  const lenses = state.lenses.map((l) => `<circle cx="${l.x}" cy="${l.y}" r="${l.r}" fill="#1d3a4a" fill-opacity="0.85" stroke="#7fd3ff" stroke-width="1.5"/>`).join("");
  const labels = state.lenses.map((l, i) => `<text wb-at="${l.x} ${l.y + l.r}" dy="16" text-anchor="middle" font-size="12" fill="#cfe8ff">lens ${i} · r ${Number(l.r.toFixed(2))}</text>`).join("");
  const handles = grips.map((g) => `<circle wb-grip="${g.id}" wb-index="${g.index}" wb-at="${g.at[0]} ${g.at[1]}" r="7" fill="${g.disabled ? "#667" : g.id === "radius" ? "#ffd27f" : "#fff"}" stroke="#101820" stroke-width="1.5"><title>${esc(g.label ?? g.id)}</title></circle>`).join("");
  return `<svg style="font-family: system-ui, sans-serif">
    <rect x="${min[0]}" y="${min[1]}" width="${w}" height="${h}" fill="#101820"/>
    <line x1="${min[0]}" y1="${axis}" x2="${max[0]}" y2="${axis}" stroke="#34506a" stroke-width="1" stroke-dasharray="6 4"/>
    ${lenses}
    ${focus === null ? "" : `<line x1="${focus}" y1="${min[1]}" x2="${focus}" y2="${max[1]}" stroke="#ffd27f" stroke-width="1"/><text wb-at="${focus} ${max[1]}" dx="6" dy="-8" font-size="12" fill="#ffd27f">focus ${params.focus}</text>`}
    ${labels}
    <text wb-at="${min[0]} ${min[1]}" dx="8" dy="18" font-size="13" font-weight="600" fill="#cfe8ff">${typeof reads.count === "number" ? reads.count : "?"} lenses</text>
    ${handles}
  </svg>`;
}
