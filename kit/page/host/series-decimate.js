// A history shown from a bounded number of points: the points are grouped in buckets of equal count, each keeping its
// lowest and highest point, so a one-sample spike survives and a draw costs the same at any age. Streaming: adding a
// point is O(1) amortized, and when the buckets pass CAP, neighbors merge in pairs (each then holds twice the points).

/** Buckets kept before neighbors merge. */
const CAP = 200;
/** The most points a view holds: the first, two a bucket, the open bucket's two and the last. A series no longer than this is shown whole. */
export const VIEW_POINTS = 2 * CAP + 4;

/** @typedef {{ T: number, y: number }} Point */
/** @typedef {{ n: number, tmin: number, ymin: number, tmax: number, ymax: number }} Bucket */

export class Decimator {
  /** @type {Point | null} */ first = null;
  /** @type {Point | null} */ last = null;
  /** @type {Bucket[]} */ buckets = [];
  /** @type {Bucket | null} */ open = null;
  /** The points a bucket takes before it closes. */
  width = 1;

  /** @param {number} T @param {number} y  later than every point added */
  add(T, y) {
    this.first ??= { T, y };
    this.last = { T, y };
    const b = (this.open ??= { n: 0, tmin: T, ymin: y, tmax: T, ymax: y });
    if (y < b.ymin) { b.ymin = y; b.tmin = T; }
    if (y > b.ymax) { b.ymax = y; b.tmax = T; }
    b.n += 1;
    if (b.n < this.width) return;
    this.buckets.push(b);
    this.open = null;
    if (this.buckets.length > CAP) this.merge();
  }

  /** Neighbors become one bucket each, and a bucket takes twice the points. */
  merge() {
    const out = [];
    for (let i = 0; i < this.buckets.length; i += 2) {
      const a = this.buckets[i], b = this.buckets[i + 1];
      if (!b) { out.push(a); break; }
      out.push({
        n: a.n + b.n,
        ...(b.ymin < a.ymin ? { tmin: b.tmin, ymin: b.ymin } : { tmin: a.tmin, ymin: a.ymin }),
        ...(b.ymax > a.ymax ? { tmax: b.tmax, ymax: b.ymax } : { tmax: a.tmax, ymax: a.ymax }),
      });
    }
    this.buckets = out;
    this.width *= 2;
  }

  /** Starts over from these points, in time order. @param {Point[]} points */
  reset(points) {
    this.first = this.last = this.open = null;
    this.buckets = [];
    this.width = 1;
    for (const p of points) this.add(p.T, p.y);
  }

  /** The points to draw, in time order: at most VIEW_POINTS. @returns {Point[]} */
  points() {
    if (!this.first || !this.last) return [];
    /** @type {Point[]} */
    const out = [this.first];
    /** @param {number} T @param {number} y */
    const push = (T, y) => { const p = out[out.length - 1]; if (p.T !== T || p.y !== y) out.push({ T, y }); };
    for (const b of this.open ? [...this.buckets, this.open] : this.buckets) {
      if (b.tmin <= b.tmax) { push(b.tmin, b.ymin); push(b.tmax, b.ymax); } else { push(b.tmax, b.ymax); push(b.tmin, b.ymin); }
    }
    push(this.last.T, this.last.y);
    return out;
  }
}

/** A series' points as a view: whole when short, else decimated. @param {Point[]} pts */
export function decimated(pts) {
  const d = new Decimator();
  d.reset(pts);
  return d.points();
}
