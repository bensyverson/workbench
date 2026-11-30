const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

const RADIUS = 38;
const CENTER_Y = 55;

// The scale runs 270 degrees clockwise, from lower left (t = 0) to lower right (t = 1).
function point(cx, t, r) {
  const a = (135 + 270 * t) * Math.PI / 180;
  return [(cx + r * Math.cos(a)).toFixed(2), (CENTER_Y + r * Math.sin(a)).toFixed(2)];
}

function arc(cx, from, to, color, width) {
  const large = (to - from) * 270 > 180 ? 1 : 0;
  return `<path d="M ${point(cx, from, RADIUS).join(" ")} A ${RADIUS} ${RADIUS} 0 ${large} 1 ${point(cx, to, RADIUS).join(" ")}" fill="none" stroke="${color}" stroke-width="${width}"/>`;
}

function line(a, b, color, width) {
  return `<line x1="${a[0]}" y1="${a[1]}" x2="${b[0]}" y2="${b[1]}" stroke="${color}" stroke-width="${width}"/>`;
}

function label(x, y, size, color, text) {
  return `<text wb-at="${x} ${y}" text-anchor="middle" font-size="${size}" fill="${color}">${esc(text)}</text>`;
}

function dial(d, i) {
  const cx = 100 * i + 50;
  const t = (v) => Math.min(1, Math.max(0, (v - d.min) / (d.max - d.min)));
  const color = d.over ? "#d33" : "currentColor";
  return [
    arc(cx, 0, 1, "#999", 4),
    t(d.limit) < 1 ? arc(cx, t(d.limit), 1, "#d33", 4) : "",
    line(point(cx, t(d.limit), RADIUS - 7), point(cx, t(d.limit), RADIUS + 6), "#d33", 2),
    d.seen ? line([cx, CENTER_Y], point(cx, t(d.value), RADIUS - 5), color, 3) : "",
    label(cx, 80, 15, color, d.seen ? Number(d.value.toFixed(2)) : "--"),
    label(cx, 95, 10, "#999", `limit ${Number(d.limit.toFixed(2))}`),
    label(cx, 108, 12, "currentColor", d.name),
  ].join("");
}

export function render(snapshot) {
  return `<svg>${snapshot.state.dials.map(dial).join("")}</svg>`;
}
