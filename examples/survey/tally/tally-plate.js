// The plate: a box in cells and one line of text at its left edge, marked with its frame point (wb-at) and sized in
// pixels. Pure, and it decides nothing: the counts are the state's, and whether the tally is done is a read.

const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

export function render(snapshot) {
  const { state, reads } = snapshot;
  const done = reads.done === true;
  return `<svg style="font-family: system-ui, sans-serif">
    <rect x="0" y="0" width="60" height="8" fill="${done ? "#1f5c3a" : "#14202b"}" fill-opacity="0.85" stroke="#9fb4c8" stroke-width="1"/>
    <text wb-at="2 4" dy="4" font-size="12" font-weight="600" fill="#ffffff">${esc(state.title)} · ${state.found} found · ${state.points} pts · ${done ? "all found" : `${state.left} left`}</text>
  </svg>`;
}
