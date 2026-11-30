// The dials' picture. A pure function of the snapshot: the same state gives the same markup.
// Geometry is in panel units (see the frame in gauge.dialect.js); text and marker sizes are pixels.

const R = 4; // dial radius, in panel units
const START = -135; // the scale runs clockwise from -135 to +135 degrees, 0 at the top
const SWEEP = 270;

const esc = (text) =>
  String(text)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");

// The point at angle deg and radius r around the dial centred at cx, 5.
const at = (cx, deg, r) => {
  const a = (deg * Math.PI) / 180;
  return [cx + r * Math.sin(a), 5 - r * Math.cos(a)];
};

// Where a value sits on the scale, as an angle in degrees, clamped to the scale.
const angleOf = (d, v) => {
  const f = Math.min(1, Math.max(0, (v - d.min) / (d.max - d.min)));
  return START + SWEEP * f;
};

export function render(snapshot) {
  const dials = snapshot.state.dials;
  const parts = [];

  Object.keys(dials).forEach((name, i) => {
    const d = dials[name];
    const cx = 10 * i + 5;
    const colour = d.over ? "#b42318" : "#1d4ed8";

    const [sx, sy] = at(cx, START, R);
    const [ex, ey] = at(cx, START + SWEEP, R);
    parts.push(
      `<path d="M ${sx} ${sy} A ${R} ${R} 0 1 1 ${ex} ${ey}" fill="none" stroke="#9ca3af" stroke-width="2"/>`,
    );

    const [lx, ly] = at(cx, angleOf(d, d.limit), R);
    const [tx, ty] = at(cx, angleOf(d, d.limit), R + 1);
    parts.push(
      `<line x1="${lx}" y1="${ly}" x2="${tx}" y2="${ty}" stroke="#b42318" stroke-width="3"/>`,
    );

    if (d.value != null) {
      const [nx, ny] = at(cx, angleOf(d, d.value), R - 0.8);
      parts.push(
        `<line x1="${cx}" y1="5" x2="${nx}" y2="${ny}" stroke="${colour}" stroke-width="3"/>`,
      );
    }

    // Five marks on the scale. Each is a click that sets the limit to its value.
    for (let k = 0; k <= 4; k++) {
      const v = Number((d.min + ((d.max - d.min) * k) / 4).toFixed(6));
      const [px, py] = at(cx, START + (SWEEP * k) / 4, R + 1.5);
      const value = esc(JSON.stringify({ key: name, value: v }));
      parts.push(
        `<circle wb-at="${px} ${py}" r="6" fill="#e5e7eb" stroke="#374151" stroke-width="1" wb-control="setLimit" wb-value='${value}'/>`,
      );
    }

    const [nameX, nameY] = [cx, 9.4];
    parts.push(
      `<text wb-at="${nameX} ${nameY}" font-size="12" text-anchor="middle">${esc(name)}</text>`,
    );
    const shown = d.value == null ? "no reading" : esc(d.value);
    const [valX, valY] = [cx, 6.9];
    parts.push(
      `<text wb-at="${valX} ${valY}" font-size="11" text-anchor="middle" fill="${colour}">${shown}</text>`,
    );
  });

  return `<svg>${parts.join("")}</svg>`;
}
