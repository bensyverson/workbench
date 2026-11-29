// The cross-section: a pure function of the snapshot. It draws the run's state; it computes no optics.

const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");

const STYLE = {
  lens: { stroke: "#1f2937", width: "1.6" },
  stop: { stroke: "#111827", width: "3" },
  image: { stroke: "#b45309", width: "2.4" },
  axis: { stroke: "#9ca3af", width: "0.8", dash: "4 3" },
  ray: { stroke: "#2563eb", width: "0.9" },
  miss: { stroke: "#d1d5db", width: "0.7" },
};

export function render(snapshot) {
  const s = snapshot.state;
  const min = snapshot.frame.extent.min;

  const geometry = s.lines
    .map((l) => {
      const st = STYLE[l.kind];
      const dash = st.dash ? ` stroke-dasharray="${st.dash}"` : "";
      return `<line x1="${l.a[0]}" y1="${l.a[1]}" x2="${l.b[0]}" y2="${l.b[1]}" stroke="${st.stroke}" stroke-width="${st.width}"${dash}/>`;
    })
    .join("");

  const handles = snapshot.grips
    .map(
      (g) =>
        `<circle wb-grip="${esc(g.id)}" wb-index="${g.index}" wb-at="${g.at[0]} ${g.at[1]}" r="6" fill="#f59e0b" stroke="#78350f" stroke-width="1.2"/>`,
    )
    .join("");

  const caption = `<text wb-at="${min[0]} ${min[1]}" dx="8" dy="16" font-size="12" fill="#111827">${esc(
    s.error !== "" ? `error: ${s.error}` : s.caption,
  )}</text>`;

  const controls =
    `<foreignObject wb-at="${min[0]} ${min[1]}" x="8" y="26" width="420" height="60">` +
    `<div><span>field </span><input type="range" wb-control="field" min="0" max="20" step="0.5" value="${s.fieldDeg}"/>` +
    `<span> f/</span><input type="number" wb-control="fNumber" min="0.9" max="16" step="0.1" value="${s.fNumber}"/></div>` +
    `</foreignObject>`;

  return `<svg>${geometry}${handles}${caption}${controls}</svg>`;
}
