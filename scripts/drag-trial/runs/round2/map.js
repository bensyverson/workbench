// A survey map: stakes are dragged between three zones. A drop outside every
// zone sends a cancel, and the step puts the stake back where it was.

const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

// Zones in frame units (100 by 60 meters, x right, y down).
const ZONES = [
  { name: "orchard", x: 4, y: 6, width: 40, height: 22, fill: "#dcefd0" },
  { name: "quarry", x: 56, y: 6, width: 40, height: 22, fill: "#e4e0d8" },
  { name: "meadow", x: 30, y: 34, width: 40, height: 20, fill: "#d6e6f2" },
];

function zone(z) {
  return `<rect x="${z.x}" y="${z.y}" width="${z.width}" height="${z.height}" fill="${z.fill}" stroke="#888" stroke-width="1" wb-over='{"zone": "${esc(z.name)}"}'/>` +
    `<text wb-at="${z.x} ${z.y}" dx="6" dy="14" font-size="12" pointer-events="none">${esc(z.name)}</text>`;
}

function stake(s) {
  const [x, y] = s.at;
  const id = esc(s.id);
  return `<circle wb-drag="moveStake" wb-value='{"id": "${id}"}' wb-point="at" wb-phase="phase" wb-at="${x} ${y}" r="7" fill="#b5462f" stroke="#fff" stroke-width="1.5"/>` +
    `<text wb-at="${x} ${y}" dx="10" dy="4" font-size="12" pointer-events="none">${id}</text>`;
}

export function render(snapshot) {
  const zones = ZONES.map(zone).join("");
  const stakes = snapshot.state.stakes.map(stake).join("");
  return `<svg>${zones}${stakes}</svg>`;
}
