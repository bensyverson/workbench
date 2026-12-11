/**
 * The per-op summary drive.mjs prints, from the posts and answers its instrument logged.
 *
 * Answers are paired with posts **per worker**: the page runs two workers (the editor core's and the run worker's)
 * with independent message-id counters, so one id is posted to both, and pairing by id alone matched a `liveframe`
 * post with a later `logtail` answer from the other worker and read its latency as the frame's (leaf uFSS9p).
 * `instrument.html` tags every post and answer with the index of the Worker instance it belongs to (`w`).
 *
 * Plain and self-contained: `drive.mjs` stringifies `summarize` into the script it evaluates in the page, so it
 * may not import anything.
 * @param {{ id: number | undefined, op: string, t: number, w: number }[]} posts
 * @param {{ id: number | undefined, t: number, w: number, work?: number }[]} answers
 * @param {number} wallMs the window the posts fall in
 * @param {number} slow the slowdown factor the page ran under
 */
export function summarize(posts, answers, wallMs, slow) {
  /** Answers by message, keyed by worker and id: an id posted to both workers answers each post once. */
  const ans = new Map();
  for (const a of answers) if (a.id !== undefined) ans.set(a.w + ":" + a.id, a);
  /** @type {Record<string, { n: number, lat: number[], work: number[] }>} */
  const by = {};
  for (const p of posts) {
    const a = ans.get(p.w + ":" + p.id);
    const b = (by[p.op] ??= { n: 0, lat: [], work: [] });
    b.n++;
    if (a) {
      b.lat.push(a.t - p.t);
      b.work.push(a.work ?? 0);
    }
  }
  const q = (/** @type {number[]} */ xs, /** @type {number} */ f) =>
    xs.length ? Math.round([...xs].sort((x, y) => x - y)[Math.floor(xs.length * f)] * 100) / 100 : null;
  const sum = (/** @type {number[]} */ xs) => xs.reduce((x, y) => x + y, 0);
  /** @type {Record<string, { n: number, perSecond: number, workMed: number | null, workP95: number | null, latMed: number | null, latP95: number | null, latMax: number | null, workerShare: string }>} */
  const ops = {};
  for (const [k, v] of Object.entries(by)) {
    ops[k] = {
      n: v.n,
      perSecond: Math.round((v.n / wallMs) * 10000) / 10,
      workMed: q(v.work, 0.5),
      workP95: q(v.work, 0.95),
      latMed: q(v.lat, 0.5),
      latP95: q(v.lat, 0.95),
      latMax: q(v.lat, 0.999),
      workerShare: Math.round((sum(v.work) * slow) / wallMs * 1000) / 10 + "%",
    };
  }
  return ops;
}