// The performance chart: transverse ray aberration against pupil height, on axis and at the sensor's corner. Drawn from
// the state's two fans; a pure function. Axes at the plot's left and bottom edges, labeled.

const W = 400, H = 300, L = 50, R = 20, T = 20, B = 40;

/** @param {number} v */
const num = (v) => Number(v.toFixed(2));

/** @param {any} snapshot */
export function render(snapshot) {
  const { state, params, ranges } = snapshot;
  const fans = [["on axis", "#ffcc66", state.fanAxis ?? []], ["at the corner", "#7fd3ff", state.fanField ?? []]];
  const top = Math.max(1e-6, ...fans.flatMap(([, , f]) => f.map((/** @type {any} */ q) => Math.abs(q.e))));
  const px = (/** @type {number} */ p) => num(L + ((p + 1) / 2) * (W - L - R));
  const py = (/** @type {number} */ e) => num(T + (H - T - B) / 2 - (e / top) * ((H - T - B) / 2));
  const curves = fans.map(([, color, f]) => `<polyline points="${f.map((/** @type {any} */ q) => `${px(q.p)},${py(q.e)}`).join(" ")}" fill="none" stroke="${color}" stroke-width="1.5"/>`).join("");
  const key = fans.map(([name, color], i) => `<text x="${L + 8}" y="${T + 14 + 14 * i}" font-size="11" fill="${color}">${name}</text>`).join("");
  const sensor = ranges.sensor ? `<input type="range" min="${ranges.sensor.min}" max="${ranges.sensor.max}" step="1" value="${params.sensor}" wb-param="sensor"/>` : "";
  return `<div style="font-family: system-ui, sans-serif">
    <svg viewBox="0 0 ${W} ${H}" width="100%" height="${H}">
      <rect x="0" y="0" width="${W}" height="${H}" fill="#101820"/>
      <line x1="${L}" y1="${T}" x2="${L}" y2="${H - B}" stroke="#889" stroke-width="1"/>
      <line x1="${L}" y1="${py(0)}" x2="${W - R}" y2="${py(0)}" stroke="#889" stroke-width="1"/>
      <text x="${L - 6}" y="${T + 4}" font-size="10" text-anchor="end" fill="#dde">${num(top)}</text>
      <text x="${L - 6}" y="${H - B}" font-size="10" text-anchor="end" fill="#dde">${num(-top)}</text>
      <text x="${px(-1)}" y="${H - B + 14}" font-size="10" text-anchor="middle" fill="#dde">-1</text>
      <text x="${px(1)}" y="${H - B + 14}" font-size="10" text-anchor="middle" fill="#dde">1</text>
      <text x="${(L + W - R) / 2}" y="${H - 8}" font-size="11" text-anchor="middle" fill="#dde">pupil height (fraction of the aperture)</text>
      <text x="12" y="${H / 2}" font-size="11" text-anchor="middle" fill="#dde" transform="rotate(-90 12 ${H / 2})">transverse aberration (mm)</text>
      ${curves}${key}
    </svg>
    <label>sensor diagonal (mm) ${sensor}</label>
  </div>`;
}
