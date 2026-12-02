// Draws the outlines the runtime computed. It decides nothing: it maps state to SVG.
const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");

// Frame units are the glyph's units with y negated (the frame's y points down).
function glyphPath(glyph, dx) {
  let d = "";
  let contour = null;
  let first = null;
  let pending = [];
  const X = (n) => n.x + dx;
  const Y = (n) => -n.y;
  const close = () => {
    if (first === null) return;
    if (pending.length === 2) d += `C${pending[0].x + dx} ${-pending[0].y} ${pending[1].x + dx} ${-pending[1].y} ${X(first)} ${Y(first)}`;
    d += "Z";
    pending = [];
  };
  for (const n of glyph.nodes) {
    if (n.contour !== contour) {
      close();
      contour = n.contour;
      first = n;
      d += `M${X(n)} ${Y(n)}`;
      continue;
    }
    if (n.kind === "OFFCURVE") pending.push(n);
    else if (n.kind === "CURVE" && pending.length === 2) {
      d += `C${pending[0].x + dx} ${-pending[0].y} ${pending[1].x + dx} ${-pending[1].y} ${X(n)} ${Y(n)}`;
      pending = [];
    } else {
      d += `L${X(n)} ${Y(n)}`;
      pending = [];
    }
  }
  close();
  return d;
}

export function render(snapshot) {
  const s = snapshot.state;
  const figures = s.line
    .map((item) => {
      const glyph = s.glyphs[item.glyph];
      return `<path d="${glyphPath(glyph, item.dx)}" fill="#1d1d1b" data-glyph="${esc(glyph.name)}"/>`;
    })
    .join("");
  const guides =
    `<line x1="-100" y1="0" x2="2400" y2="0" stroke="#8899aa" stroke-width="1" vector-effect="non-scaling-stroke"/>` +
    `<line x1="-100" y1="${-s.xHeight}" x2="2400" y2="${-s.xHeight}" stroke="#aabbcc" stroke-width="1" vector-effect="non-scaling-stroke"/>` +
    `<line x1="-100" y1="${-s.capHeight}" x2="2400" y2="${-s.capHeight}" stroke="#aabbcc" stroke-width="1" vector-effect="non-scaling-stroke"/>`;
  const handles = snapshot.grips
    .map((g) => {
      const [x, y] = g.at;
      return (
        `<circle wb-grip="${esc(g.id)}" wb-at="${x} ${y}" r="9" fill="#d9480f" stroke="#ffffff" stroke-width="2"/>` +
        `<text wb-at="${x} ${y}" dx="14" dy="4" font-size="12" fill="#d9480f">${esc(g.label ?? g.id)}</text>`
      );
    })
    .join("");
  return `<svg>${guides}${figures}${handles}</svg>`;
}
