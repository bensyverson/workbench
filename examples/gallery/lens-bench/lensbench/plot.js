// Drawing helpers the chart views share: escaping, number formats, nice ticks and a labeled plot area.

export const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

/** Rounds for markup: at most `d` decimals, no trailing zeros, and no "-0". */
export const num = (x, d = 2) => {
  const v = Math.round(x * 10 ** d) / 10 ** d;
  return Object.is(v, -0) || !Number.isFinite(v) ? "0" : String(v);
};

export const WAVE_COLORS = ["#2f6fdb", "#2a9a3a", "#d22f2f"];     // F, d, C
export const WAVE_NAMES = ["F 486 nm", "d 588 nm", "C 656 nm"];
export const FIELD_COLORS = ["#2a8a3a", "#d2691e", "#7b3fb8"];    // on axis, 0.7 field, full field
export const INK = "#222";
export const DIM = "#666";

/** Round tick values covering [lo, hi]: about `count` of them. */
export function ticks(lo, hi, count = 5) {
  const span = hi - lo > 0 ? hi - lo : 1;
  const raw = span / count;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 5, 10].map((m) => m * mag).find((s) => s >= raw) ?? 10 * mag;
  const out = [];
  for (let v = Math.ceil(lo / step - 1e-9) * step; v <= hi + step * 1e-9; v += step) out.push(Math.abs(v) < step * 1e-9 ? 0 : v);
  return out;
}

export const tickLabel = (v) => {
  const a = Math.abs(v);
  if (a === 0) return "0";
  if (a >= 100) return v.toFixed(0);
  if (a >= 10) return num(v, 1);
  if (a >= 1) return num(v, 2);
  return num(v, 3);
};

/**
 * A plot area at (left, top) of the given size over the data ranges xr and yr, with grid, tick labels, axis titles and a title.
 * Returns the markup for the frame and the two functions that map data to pixels.
 */
export function axes({ left, top, width, height, xr, yr, xlabel, ylabel, title, zeroLine = true }) {
  const X = (x) => left + ((x - xr[0]) / (xr[1] - xr[0] || 1)) * width;
  const Y = (y) => top + height - ((y - yr[0]) / (yr[1] - yr[0] || 1)) * height;
  let s = "";
  for (const v of ticks(xr[0], xr[1], 5)) {
    s += `<line x1="${num(X(v))}" y1="${top}" x2="${num(X(v))}" y2="${top + height}" stroke="#e2e2e2"/>`;
    s += `<text x="${num(X(v))}" y="${top + height + 14}" font-size="11" text-anchor="middle" fill="${DIM}">${tickLabel(v)}</text>`;
  }
  for (const v of ticks(yr[0], yr[1], 4)) {
    s += `<line x1="${left}" y1="${num(Y(v))}" x2="${left + width}" y2="${num(Y(v))}" stroke="#e2e2e2"/>`;
    s += `<text x="${left - 6}" y="${num(Y(v) + 4)}" font-size="11" text-anchor="end" fill="${DIM}">${tickLabel(v)}</text>`;
  }
  if (zeroLine && yr[0] < 0 && yr[1] > 0) s += `<line x1="${left}" y1="${num(Y(0))}" x2="${left + width}" y2="${num(Y(0))}" stroke="#999"/>`;
  if (zeroLine && xr[0] < 0 && xr[1] > 0) s += `<line x1="${num(X(0))}" y1="${top}" x2="${num(X(0))}" y2="${top + height}" stroke="#999"/>`;
  s += `<rect x="${left}" y="${top}" width="${width}" height="${height}" fill="none" stroke="${INK}"/>`;
  s += `<text x="${left + width / 2}" y="${top - 8}" font-size="13" font-weight="bold" text-anchor="middle" fill="${INK}">${esc(title)}</text>`;
  s += `<text x="${left + width / 2}" y="${top + height + 30}" font-size="11" text-anchor="middle" fill="${INK}">${esc(xlabel)}</text>`;
  s += `<text x="${left - 40}" y="${top + height / 2}" font-size="11" text-anchor="middle" fill="${INK}" transform="rotate(-90 ${left - 40} ${top + height / 2})">${esc(ylabel)}</text>`;
  return { svg: s, X, Y };
}

/** A polyline through data points, mapped by X and Y. */
export const line = (pts, X, Y, color, width = 2, dash = "") =>
  (pts.length < 2 ? "" : `<polyline points="${pts.map((p) => `${num(X(p[0]))},${num(Y(p[1]))}`).join(" ")}" fill="none" stroke="${color}" stroke-width="${width}"${dash === "" ? "" : ` stroke-dasharray="${dash}"`}/>`);

/** The data range of a list of values, widened so it never has zero span and always holds `include`. */
export function range(values, include = [], pad = 0.08) {
  let lo = Math.min(...values, ...include);
  let hi = Math.max(...values, ...include);
  if (!Number.isFinite(lo) || !Number.isFinite(hi)) { lo = -1; hi = 1; }
  if (hi - lo < 1e-9) { lo -= 0.5; hi += 0.5; }
  const p = (hi - lo) * pad;
  return [lo - p, hi + p];
}

/** A key: swatches with labels, laid out in a row from (x, y). */
export function legend(items, x, y) {
  let s = "";
  let at = x;
  for (const [color, label] of items) {
    s += `<line x1="${at}" y1="${y}" x2="${at + 22}" y2="${y}" stroke="${color}" stroke-width="3"/><text x="${at + 28}" y="${y + 4}" font-size="11" fill="${INK}">${esc(label)}</text>`;
    at += 40 + label.length * 6;
  }
  return s;
}

export const open = (w, h) => `<svg viewBox="0 0 ${w} ${h}" width="100%" height="100%" preserveAspectRatio="xMidYMid meet" font-family="sans-serif"><rect x="0" y="0" width="${w}" height="${h}" fill="#fff"/>`;
