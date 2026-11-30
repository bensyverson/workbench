// The survey yard: 100 by 60 meters, stakes and three zones. A stake is dragged
// with the proposed wb-drag gesture (docs/drag.md); the record it sends is
// { id, zone, at, phase }. zone is "none" over no zone (the background says so).

const esc = (text) =>
  String(text)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");

const NO_ZONE = "none";
const STAKE_RADIUS_PX = 6;

const attrJson = (value) => esc(JSON.stringify(value));

function background(extent) {
  const [x0, y0] = extent.min;
  const [x1, y1] = extent.max;
  return `<rect wb-over='${attrJson({ zone: NO_ZONE })}' x="${x0}" y="${y0}" width="${x1 - x0}" height="${y1 - y0}" fill="none"/>`;
}

function zone(z) {
  const [x, y, w, h] = z.rect;
  return (
    `<rect wb-over='${attrJson({ zone: z.name })}' x="${x}" y="${y}" width="${w}" height="${h}" ` +
    `fill="#e8f0fa" fill-opacity="0.6" stroke="#4a6b8a" stroke-width="1"/>` +
    `<text wb-at="${x} ${y}" dx="4" dy="14" font-size="12" fill="#4a6b8a">${esc(z.name)}</text>`
  );
}

function stake(s) {
  const [x, y] = s.at;
  return (
    `<g wb-drag="moveStake" wb-value='${attrJson({ id: s.id })}' wb-point="at" wb-phase="phase" wb-at="${x} ${y}">` +
    `<circle cx="0" cy="0" r="${STAKE_RADIUS_PX}" fill="#c2410c"/>` +
    `</g>`
  );
}

export function render(snapshot) {
  const { state, frame } = snapshot;
  const zones = state.zones.map(zone).join("");
  const stakes = state.stakes.map(stake).join("");
  return `<svg>${background(frame.extent)}${zones}${stakes}</svg>`;
}
