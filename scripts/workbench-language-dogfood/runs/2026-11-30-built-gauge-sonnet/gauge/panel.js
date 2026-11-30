const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
const shown = (x) => String(Math.round(x * 100) / 100);
const HUB = 62;

// The point at radius r where x sits on a half circle from min (left) to max (right).
function at(dial, cx, x, r) {
  const share = Math.min(1, Math.max(0, (x - dial.min) / (dial.max - dial.min)));
  const angle = Math.PI * (1 - share);
  return `${(cx + r * Math.cos(angle)).toFixed(2)} ${(HUB - r * Math.sin(angle)).toFixed(2)}`;
}

function draw(dial, i) {
  const cx = 100 * i + 50;
  const color = dial.over ? "#c62828" : "#37474f";
  const needle = dial.value === null ? "" :
    `<path d="M ${cx} ${HUB} L ${at(dial, cx, dial.value, 34)}" fill="none" stroke="${color}" stroke-width="3"/>`;
  return `<path d="M ${cx - 40} ${HUB} A 40 40 0 0 1 ${cx + 40} ${HUB}" fill="none" stroke="#90a4ae" stroke-width="4"/>`
    + `<path d="M ${at(dial, cx, dial.limit, 33)} L ${at(dial, cx, dial.limit, 44)}" fill="none" stroke="#c62828" stroke-width="3"/>`
    + needle
    + `<text wb-at="${cx} 80" text-anchor="middle" font-size="13" fill="${color}">${esc(dial.name)}</text>`
    + `<text wb-at="${cx} 93" text-anchor="middle" font-size="12" fill="${color}">${dial.value === null ? "-" : shown(dial.value)} / ${shown(dial.limit)}</text>`;
}

export function render(snapshot) {
  return `<svg>${snapshot.state.dials.map(draw).join("")}</svg>`;
}
