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
 * one color and every other cell another. `ref` is lit where its pixel is not its most common color.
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
  for (let k = Math.floor(Math.min(shot.width / ref.width, shot.height / ref.height)); k >= 1; k--) {
    const d = k - 1;
    for (let y = 0; y + ref.height * k <= shot.height; y++) {
      for (let x = 0; x + ref.width * k <= shot.width; x++) {
        const lit = rgb(shot, x + on[0][0] * k, y + on[0][1] * k);
        const unlit = rgb(shot, x + off[0][0] * k, y + off[0][1] * k);
        if (lit === unlit) continue;
        const holds = cells.every(([cx, cy, isOn]) => {
          const want = isOn ? lit : unlit;
          return rgb(shot, x + cx * k, y + cy * k) === want && rgb(shot, x + cx * k + d, y + cy * k + d) === want;
        });
        if (holds) return { x, y, k };
      }
    }
  }
  return null;
}

/**
 * Whether the shot is a payoff curve: a line (or the top of a filled area) that falls from the upper left to the lower
 * right, in any colors. The ink is every pixel that is not the shot's most common color; a gridline or an axis (a row or
 * column more than 60% ink) is not the curve and is left out, and the curve is the top edge of what is left, which must
 * sit at least 8% of the shot's height lower in its right quarter than in its left quarter. `ink` is the count of ink
 * pixels, to be compared with the reference's.
 * @param {Image} img
 * @returns {{ ink: number, falls: boolean }}
 */
export function payoffCurve(img) {
  /** @type {Map<number, number>} */
  const count = new Map();
  for (let y = 0; y < img.height; y++) for (let x = 0; x < img.width; x++) count.set(rgb(img, x, y), (count.get(rgb(img, x, y)) ?? 0) + 1);
  const bg = [...count].sort((a, b) => b[1] - a[1])[0][0];
  const isInk = (/** @type {number} */ x, /** @type {number} */ y) => rgb(img, x, y) !== bg;
  let ink = 0;
  const rows = new Array(img.height).fill(0);
  const cols = new Array(img.width).fill(0);
  for (let y = 0; y < img.height; y++) {
    for (let x = 0; x < img.width; x++) {
      if (isInk(x, y)) {
        ink++;
        rows[y]++;
        cols[x]++;
      }
    }
  }
  /** @type {number[]} the top edge of each column that holds curve ink, -1 for none */
  const top = new Array(img.width).fill(-1);
  for (let x = 0; x < img.width; x++) {
    if (cols[x] > 0.6 * img.height) continue;
    for (let y = 0; y < img.height; y++) {
      if (rows[y] <= 0.6 * img.width && isInk(x, y)) {
        top[x] = y;
        break;
      }
    }
  }
  const xs = top.flatMap((y, x) => (y >= 0 ? [x] : []));
  if (xs.length < img.width * 0.3) return { ink, falls: false };
  const [first, last] = [xs[0], xs[xs.length - 1]];
  const quarter = Math.max(1, Math.floor((last - first + 1) / 4));
  const mean = (/** @type {number[]} */ from) => from.reduce((s, x) => s + top[x], 0) / from.length;
  const left = mean(xs.filter((x) => x < first + quarter));
  const right = mean(xs.filter((x) => x > last - quarter));
  return { ink, falls: right - left >= 0.08 * img.height };
}
