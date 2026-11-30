const esc = (text) =>
  String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

const BAR_X = 20;
const BAR_W = 80;
const SEGMENTS = 8;

// A pure function of the snapshot: the same state always gives the same markup.
// Each dial is one row of 10 frame units. A click on a segment sends the limit
// that segment stands for.
export function render(snapshot) {
  let out = "";
  snapshot.state.dials.forEach((d, i) => {
    const top = 10 * i;
    const span = d.max - d.min;
    const at = (v) => BAR_X + (BAR_W * (v - d.min)) / span;
    out += `<text wb-at="0 ${top + 5}" dy="4" font-size="12">${esc(d.name)}</text>`;
    out += `<rect x="${BAR_X}" y="${top + 2}" width="${BAR_W}" height="6" fill="#dddddd"/>`;
    if (d.reading !== null) {
      const end = Math.min(Math.max(at(d.reading), BAR_X), BAR_X + BAR_W);
      out += `<rect x="${BAR_X}" y="${top + 2}" width="${end - BAR_X}" height="6" fill="${d.over ? "#cc2200" : "#3388aa"}"/>`;
    }
    out += `<rect x="${at(d.limit) - 0.5}" y="${top}" width="1" height="10" fill="#000000"/>`;
    for (let k = 0; k < SEGMENTS; k++) {
      const value = k === SEGMENTS - 1 ? d.max : d.min + (span * (k + 1)) / SEGMENTS;
      out +=
        `<rect x="${BAR_X + (BAR_W * k) / SEGMENTS}" y="${top}" width="${BAR_W / SEGMENTS}" height="10"` +
        ` fill="#000000" fill-opacity="0" wb-control="limit" wb-value='{"key":"${esc(d.name)}","value":${value}}'/>`;
    }
  });
  return `<svg>${out}</svg>`;
}
