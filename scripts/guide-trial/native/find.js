// Finds a task's picture inside a leg's own layout: a leg may put labels, readouts and controls around the Program's
// picture, so the check asks where the picture is rather than what shape the whole shot is. The reference is the same
// run of the task's reference main.c (or the sample picture itself).
/** @typedef {{ width: number, height: number, channels: number, data: Uint8Array }} Image */
/** @typedef {{ x: number, y: number, k: number }} Place  top left, and how many shot pixels to a reference pixel */

/**
 * The region as an image of its own.
 * @param {Image} img
 * @returns {Image}
 */
export function crop(img, /** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ width, /** @type {number} */ height) {
  const c = img.channels;
  const data = new Uint8Array(width * height * c);
  for (let row = 0; row < height; row++) data.set(img.data.subarray(((y + row) * img.width + x) * c, ((y + row) * img.width + x + width) * c), row * width * c);
  return { width, height, channels: c, data };
}

const rgb = (/** @type {Image} */ img, /** @type {number} */ x, /** @type {number} */ y) => {
  const p = (y * img.width + x) * img.channels;
  return img.channels < 3 ? img.data[p] * 0x10101 : (img.data[p] << 16) | (img.data[p + 1] << 8) | img.data[p + 2];
};

/**
 * Where `ref` stands in `shot` in its own colors, at one of `scales`: at least `minShare` of a grid of sampled pixels
 * match exactly. The first place found, scales in the order given, or null.
 * @param {Image} shot
 * @param {Image} ref
 * @param {{ scales: number[], minShare?: number }} opts
 * @returns {Place | null}
 */
export function findPicture(shot, ref, { scales, minShare = 1 }) {
  // A grid coprime with most glyph and tile sizes, so a covering label costs its share and no more.
  /** @type {[number, number, number][]} */
  const samples = [];
  const cols = Math.min(ref.width, 23);
  const rows = Math.min(ref.height, 19);
  for (let j = 0; j < rows; j++) {
    for (let i = 0; i < cols; i++) {
      const x = Math.floor(((i + 0.5) * ref.width) / cols);
      const y = Math.floor(((j + 0.5) * ref.height) / rows);
      samples.push([x, y, rgb(ref, x, y)]);
    }
  }
  for (const k of scales) {
    // Two opposite corners of each pixel's k by k block: a place off by a shot pixel does not match.
    const corners = k === 1 ? [0] : [0, k - 1];
    const spare = Math.floor(samples.length * corners.length * (1 - minShare));
    for (let y = 0; y + ref.height * k <= shot.height; y++) {
      for (let x = 0; x + ref.width * k <= shot.width; x++) {
        let missed = 0;
        for (const [sx, sy, color] of samples) {
          for (const d of corners) if (rgb(shot, x + sx * k + d, y + sy * k + d) !== color) missed++;
          if (missed > spare) break;
        }
        if (missed <= spare) return { x, y, k };
      }
    }
  }
  return null;
}

/**
 * Where a two-tone screen stands in `shot`, in any two colors, at a whole scale: every cell that is lit in `ref` has
 * one color and every other cell another. `ref` is lit where its pixel is not its most common color. A solid screen is
 * pinned by its cells' block corners; a screen drawn as cells with gaps is found on the cells' centers instead.
 * @param {Image} shot
 * @param {Image} ref
 * @returns {Place | null}
 */
export function findScreen(shot, ref) {
  /** @type {Map<number, number>} */
  const count = new Map();
  for (let y = 0; y < ref.height; y++) for (let x = 0; x < ref.width; x++) count.set(rgb(ref, x, y), (count.get(rgb(ref, x, y)) ?? 0) + 1);
  const dark = [...count].sort((a, b) => b[1] - a[1])[0][0];
  /** @type {[number, number][]} */
  const on = [];
  /** @type {[number, number][]} */
  const off = [];
  for (let y = 0; y < ref.height; y++) for (let x = 0; x < ref.width; x++) (rgb(ref, x, y) === dark ? off : on).push([x, y]);
  if (!on.length || !off.length) return null;
  // Lit and unlit cells in turn, so a wrong place is refused within a few samples.
  /** @type {[number, number, boolean][]} */
  const cells = [];
  for (let i = 0; i < Math.max(on.length, off.length); i++) {
    if (i < on.length) cells.push([...on[i], true]);
    if (i < off.length) cells.push([...off[i], false]);
  }
  // A leg may draw each reference pixel as a cell with gaps (a pixel grid), which the block's far corner does not
  // hold: the strict pass pins a solid screen exactly, as before, and the loose pass, only when the strict one finds
  // no place, matches on the center of each cell's block, which a cell drawn with gaps still holds its color at. A
  // loose place may be off by half a cell: the check asks that the screen is there, not where exactly.
  const scan = (/** @type {boolean} */ strict) => {
    for (let k = Math.floor(Math.min(shot.width / ref.width, shot.height / ref.height)); k >= 1; k--) {
      const o = strict ? 0 : k >> 1; // where in the cell's block the cell is sampled
      const d = k - 1;
      for (let y = 0; y + ref.height * k <= shot.height; y++) {
        for (let x = 0; x + ref.width * k <= shot.width; x++) {
          const lit = rgb(shot, x + on[0][0] * k + o, y + on[0][1] * k + o);
          const unlit = rgb(shot, x + off[0][0] * k + o, y + off[0][1] * k + o);
          if (lit === unlit) continue;
          const holds = cells.every(([cx, cy, isOn]) => {
            const want = isOn ? lit : unlit;
            const px = x + cx * k + o;
            const py = y + cy * k + o;
            return strict ? rgb(shot, px, py) === want && rgb(shot, px + d, py + d) === want : rgb(shot, px, py) === want;
          });
          if (holds) return { x, y, k };
        }
      }
    }
    return null;
  };
  return scan(true) ?? scan(false);
}

/**
 * Whether the shot is a payoff curve: a line (or the top of a filled area) that falls from the upper left to the lower
 * right, in any colors. The shot is judged on the curve's own color, not on every pixel that differs from the most
 * common one: a leg may draw the curve on a tinted page with a white plot, a filled area and a grid, and the most
 * common color is then the fill, not the page. The other pixels are clustered by color (each channel to 4 bits, so a
 * curve's antialiased edge counts once); a cluster of at least `max(100, 1/2000)` of the pixels is a candidate for
 * the curve. In a candidate a row or column over 60% of the shot (a gridline or an axis in the candidate's own color)
 * is left out, and the curve is the top edge of what is left, which must cover 30% of the shot's columns with few
 * gaps over its span (a curve is one continuous stroke; a gridline's or a layout's leftover clusters are scattered),
 * and sit at least 8% of the shot's height lower in its right quarter than in its left quarter. The candidate that
 * falls with the most pixels wins, and `ink` is its pixel count (the largest candidate's when none falls), to be
 * compared with the reference's.
 * @param {Image} img
 * @returns {{ ink: number, falls: boolean }}
 */
export function payoffCurve(img) {
  /** @type {Map<number, number>} */
  const count = new Map();
  for (let y = 0; y < img.height; y++) for (let x = 0; x < img.width; x++) count.set(rgb(img, x, y), (count.get(rgb(img, x, y)) ?? 0) + 1);
  const bg = [...count].sort((a, b) => b[1] - a[1])[0][0];
  const bucket = /** @param {number} c */ (c) => (((c >> 20) & 15) << 8) | (((c >> 12) & 15) << 4) | ((c >> 4) & 15);
  const bgBucket = bucket(bg);
  /** @type {Map<number, number>} each candidate cluster's pixel count */
  const clusters = new Map();
  for (const [c, n] of count) {
    const key = bucket(c);
    if (key !== bgBucket) clusters.set(key, (clusters.get(key) ?? 0) + n);
  }
  const least = Math.max(100, Math.round((img.width * img.height) / 2000));
  /** @type {{ ink: number, falls: boolean } | null} the largest falling candidate */
  let best = null;
  /** @type {{ ink: number, falls: boolean } | null} the largest candidate at all */
  let any = null;
  for (const [key, n] of clusters) {
    if (n < least) continue;
    if (!any || n > any.ink) any = { ink: n, falls: false };
    const isIn = (/** @type {number} */ x, /** @type {number} */ y) => bucket(rgb(img, x, y)) === key;
    const rows = new Array(img.height).fill(0);
    const cols = new Array(img.width).fill(0);
    for (let y = 0; y < img.height; y++) for (let x = 0; x < img.width; x++) if (isIn(x, y)) (rows[y]++, cols[x]++);
    /** @type {number[]} the top edge of each column that holds curve ink, -1 for none */
    const top = new Array(img.width).fill(-1);
    for (let x = 0; x < img.width; x++) {
      if (cols[x] > 0.6 * img.height) continue;
      for (let y = 0; y < img.height; y++) {
        if (rows[y] <= 0.6 * img.width && isIn(x, y)) {
          top[x] = y;
          break;
        }
      }
    }
    const xs = top.flatMap((y, x) => (y >= 0 ? [x] : []));
    if (xs.length < img.width * 0.3) continue;
    const [first, last] = [xs[0], xs[xs.length - 1]];
    // A curve is one continuous stroke: scattered leftover clusters (a gridline's anti-aliasing, a layout's borders
    // and labels) leave many gaps and are not the curve, however they fall.
    if (xs.length < 0.9 * (last - first + 1)) continue;
    const quarter = Math.max(1, Math.floor((last - first + 1) / 4));
    const mean = (/** @type {number[]} */ from) => from.reduce((s, x) => s + top[x], 0) / from.length;
    const falls = mean(xs.filter((x) => x > last - quarter)) - mean(xs.filter((x) => x < first + quarter)) >= 0.08 * img.height;
    if (falls && (!best || n > best.ink)) best = { ink: n, falls: true };
  }
  return best ?? { ink: any?.ink ?? 0, falls: false };
}
