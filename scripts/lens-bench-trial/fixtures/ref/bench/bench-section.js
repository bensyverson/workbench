// The cross-section: surfaces, the stop and rays in the `mm` frame, a handle per Grip. A pure function; it decides nothing.

/** @param {unknown} text */
const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

/** @param {any} snapshot */
export function render(snapshot) {
  const { state, grips, frame } = snapshot;
  const [x, y] = frame.extent.min, w = frame.extent.max[0] - x, h = frame.extent.max[1] - y;
  /** @param {number[][]} points @param {string} stroke */
  const line = (points, stroke) => `<polyline points="${points.map((p) => p.join(",")).join(" ")}" fill="none" stroke="${stroke}" stroke-width="1"/>`;
  const surfaces = (state.surfaces ?? []).map((/** @type {any} */ sf) => line([[sf.z, -sf.semi], [sf.z, sf.semi]], "#7fd3ff")).join("");
  const stop = (state.surfaces ?? [])[state.stopAt];
  const stopMark = stop ? line([[stop.z, -stop.semi], [stop.z, -stop.semi * 1.3]], "#fff") + line([[stop.z, stop.semi], [stop.z, stop.semi * 1.3]], "#fff") : "";
  const rays = (state.rays ?? []).map((/** @type {any} */ r) => line(r.points, "#ffcc66")).join("");
  const handles = (grips ?? []).map((/** @type {any} */ g) => `<circle wb-grip="${esc(g.id)}" wb-index="${g.index}" wb-at="${g.at[0]} ${g.at[1]}" r="6" fill="${g.disabled ? "#666" : "#ffb454"}"/>`).join("");
  return `<svg>
    <rect x="${x}" y="${y}" width="${w}" height="${h}" fill="#101820"/>
    ${surfaces}${stopMark}${rays}
    <text wb-at="${x} ${y}" dx="8" dy="18" font-size="13" fill="#dde">EFL ${Number(state.efl).toFixed(2)} mm, BFL ${Number(state.bfl).toFixed(2)} mm, f/${Number(state.fnum).toFixed(1)}</text>
    ${handles}
  </svg>`;
}
