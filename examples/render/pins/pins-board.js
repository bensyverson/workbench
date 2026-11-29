// The board: geometry in board units, written once; each label and handle marked with its frame point (wb-at) and
// drawn around the origin in pixels. The shell lands them, keeps them in pixels, and turns a drag of a handle into
// wb-grip. Pure: the markup is a function of the snapshot alone.

const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

export function render(snapshot) {
  const { state, grips, params, reads } = snapshot;
  const hub = [100 + (params.tilt ?? 0), 50];
  const ink = state.on ? "#1d6fd1" : "#667";
  const spokes = state.pins.map((p) => `<line x1="${hub[0]}" y1="${hub[1]}" x2="${p.x}" y2="${p.y}" stroke="${ink}" stroke-width="${1 + 3 * state.gain}"/>`).join("");
  const labels = state.pins.map((p, i) => `<text wb-at="${p.x} ${p.y}" dx="13" dy="4" font-size="12" fill="currentColor">pin ${i}</text>`).join("");
  const handles = grips.map((g) => `<circle wb-grip="${g.id}" wb-index="${g.index}" wb-at="${g.at[0]} ${g.at[1]}" r="7" fill="${g.disabled ? "#bbb" : g.id === "lean" ? "#d1701d" : "#fff"}" stroke="#223" stroke-width="1.5"><title>${esc(g.label ?? g.id)}</title></circle>`).join("");
  return `<svg style="color: #223; font-family: system-ui, sans-serif">
    <rect x="0" y="0" width="200" height="100" fill="#f6f4ee" stroke="#99a" stroke-width="1"/>
    <line x1="60" y1="90" x2="140" y2="90" stroke="#99a" stroke-width="1" stroke-dasharray="${state.mode === "hard" ? "none" : "4 3"}"/>
    ${spokes}
    <circle cx="${hub[0]}" cy="${hub[1]}" r="3" fill="${ink}"/>
    ${labels}
    <text wb-at="4 4" dy="12" font-size="13" font-weight="600" fill="currentColor">${esc(state.title || "untitled")} · ${typeof reads.count === "number" ? reads.count : "?"} pins</text>
    ${handles}
  </svg>`;
}
