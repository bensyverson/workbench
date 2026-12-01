// The in-page recorder: the gap before each display frame, and where the main thread's time went in it. No DOM, so
// Node tests drive it by hand; probe.js wires it to a page.
//
// A frame's `gap` is the wall time from the frame before it, which is what the run's driver is handed. In that
// interval each span has its own time (a span inside another is not counted twice), and `blocked` is the time the main
// thread could not take a task (probe.js's heartbeat). From the two: `outside`, busy time no span saw (style, layout,
// paint, garbage collection, unwrapped code), and `idle`, which in a long frame is a frame that came late with the
// main thread free (a throttled one).

/** The kit's catch-up cap (kit/workbench's CATCH_UP), in ms: a longer gap is what N001 counts. */
export const CAP_MS = 1000 / 15;
export const OUTSIDE = "(busy outside the spans)";
export const IDLE = "(idle: the frame came late)";

/** @typedef {{ at: number, gap: number, self: Record<string, number>, blocked: number, outside: number, idle: number, capped: boolean }} Frame */
/** @typedef {{ from: number, frames: number, long: number, capped: number, gapSum: number, gapMax: number, blocked: number, busy: Record<string, number>, max: Record<string, number> }} Bucket */

/** @param {{ now: () => number, bucketMs?: number, keep?: number }} o  `keep` bounds the list of long frames */
export function createRecorder({ now, bucketMs = 30000, keep = 4000 }) {
  /** @type {number | null} */
  let first = null;
  let last = 0;
  /** @type {Record<string, number>} */
  let self = {};
  let blocked = 0;
  /** Each open span's time spent in the spans inside it. @type {number[]} */
  const open = [];
  /** @type {Bucket[]} */
  const buckets = [];
  /** @type {Frame[]} */
  const long = [];
  const totals = { frames: 0, long: 0, capped: 0, gapMax: 0, causes: /** @type {Record<string, number>} */ ({}) };
  /** The frame that last closed, and its bucket. @type {{ frame: Frame, bucket: Bucket } | null} */
  let closed = null;

  /** @param {Record<string, number>} into @param {Record<string, number>} from @param {(a: number, b: number) => number} by */
  const fold = (into, from, by) => { for (const [k, v] of Object.entries(from)) into[k] = by(into[k] ?? 0, v); };

  /** @param {number} ts */
  function close(ts) {
    const gap = ts - last;
    const busy = Object.values(self).reduce((a, b) => a + b, 0);
    const frame = { at: ts - /** @type {number} */ (first), gap, self, blocked, outside: Math.max(0, blocked - busy), idle: Math.max(0, gap - Math.max(blocked, busy)), capped: false };
    const from = Math.floor(frame.at / bucketMs) * bucketMs;
    let bucket = buckets.at(-1);
    if (!bucket || bucket.from !== from) buckets.push((bucket = { from, frames: 0, long: 0, capped: 0, gapSum: 0, gapMax: 0, blocked: 0, busy: {}, max: {} }));
    bucket.frames++;
    bucket.gapSum += gap;
    bucket.gapMax = Math.max(bucket.gapMax, gap);
    bucket.blocked += blocked;
    fold(bucket.busy, self, (a, b) => a + b);
    fold(bucket.max, self, Math.max);
    totals.frames++;
    totals.gapMax = Math.max(totals.gapMax, gap);
    // a hair over, so a gap of exactly the cap is not long by rounding
    if (gap > CAP_MS + 1e-6) {
      bucket.long++;
      totals.long++;
      const [cause] = Object.entries({ ...self, [OUTSIDE]: frame.outside, [IDLE]: frame.idle }).reduce((a, b) => (b[1] > a[1] ? b : a));
      totals.causes[cause] = (totals.causes[cause] ?? 0) + 1;
      if (long.length < keep) long.push(frame);
    }
    closed = { frame, bucket };
    self = {};
    blocked = 0;
  }

  return {
    /** A frame callback runs, with the display's time for it: the first callback of a new time closes the interval. @param {number} ts */
    frame(ts) {
      if (first === null) { first = ts; last = ts; self = {}; blocked = 0; return; }
      if (ts <= last) return;
      close(ts);
      last = ts;
    },
    /**
     * Runs `fn`, counting its own time under `name`.
     * @template R @param {string} name @param {() => R} fn @returns {R}
     */
    span(name, fn) {
      const from = now();
      open.push(0);
      try { return fn(); } finally {
        const whole = now() - from;
        self[name] = (self[name] ?? 0) + whole - /** @type {number} */ (open.pop());
        if (open.length) open[open.length - 1] += whole;
      }
    },
    /** The main thread was held for `ms`. @param {number} ms */
    blocked(ms) { blocked += ms; },
    /** The run's driver capped this frame: the interval that just closed. */
    capped() {
      totals.capped++;
      if (closed) { closed.frame.capped = true; closed.bucket.capped++; }
    },
    report: () => ({ totals, buckets, long }),
  };
}
