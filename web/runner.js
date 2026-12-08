// The run worker: a second instance of the core's wasm that holds the session (one run across settles), so a long run
// never stalls the worker that serves typing. An edit never terminates it (leaf uE2G9V): every call it answers is
// bounded, and long work runs in slices (`MORE`). Of the jobs not yet posted, the latest wins. The one termination left
// is the watchdog: a call with no answer after `WATCHDOG_MS` replaces the worker, and the page's `onLost` asks the editor
// core for a recovery job. Every branch here is about the browser; what a job or a report holds is the core's business
// (the page forwards both unread).

/** How long a call may go unanswered before the worker is replaced: about six times the slowest budget-exhausting hook
 * measured natively (design61, question 2). */
export const WATCHDOG_MS = 10_000;

/**
 * One run, as the page saw it, in absolute milliseconds.
 * @typedef {object} RunTrace
 * @property {number} job the core's tag for the run
 * @property {number} post when the job was posted to the run worker
 * @property {number} done when its report came back
 * @property {boolean} cancelled the worker was reset under it (the core restarted)
 */

/**
 * What a run came to: `report` (the worker's bytes, to hand to the editor core), `failed` (the
 * worker died or refused: the message), `superseded` (a newer job came before it was posted, so it never ran),
 * `lost` (the watchdog replaced the worker: the page asks for a recovery job), `cancelled` (the core restarted), or
 * `unavailable` (no worker could start, so the caller runs it some other way).
 * @typedef {{ report?: ArrayBuffer, failed?: string, superseded?: boolean, lost?: boolean, cancelled?: boolean, unavailable?: boolean }} RunResult
 */

/**
 * @param {() => string} makeSource the Worker's source (the same driver the editor core runs)
 * @param {ArrayBuffer} wasmBytes
 * @param {{ onFrame?: (buf: ArrayBuffer) => void, onLost?: () => void, onReplaced?: () => void, watchdogMs?: number }} [hooks]
 *   `onFrame`: a frame the worker made unasked, doing the work a call left (`MORE`); `onLost`: the watchdog replaced the
 *   worker; `onReplaced`: any worker was thrown away (a trap, the watchdog), so what it told the page (its key table, its
 *   lock) is no longer true; `watchdogMs` overrides `WATCHDOG_MS` (tests)
 */
export function createRunner(makeSource, wasmBytes, hooks = {}) {
  const now = () => performance.timeOrigin + performance.now();
  /** @type {Worker | null} */
  let worker = null;
  /** Resolves true when the current worker has instantiated the wasm, false when none could start. @type {Promise<boolean>} */
  let ready = Promise.resolve(false);
  let nextId = 0;
  /** Counts the resets, so a job still waiting for its worker to start can tell the core restarted under it. */
  let epoch = 0;
  /** @type {{ id: number, job: number, res: (r: RunResult) => void, trace: RunTrace } | null} */
  let pending = null;
  /** The one job not yet posted: a newer one replaces it (latest wins). @type {{ job: number, bytes: Uint8Array, res: (r: RunResult) => void } | null} */
  let next = null;
  let pumping = false;
  const watchdogMs = hooks.watchdogMs ?? WATCHDOG_MS;
  /** The watchdog's timer for each call posted and not answered, by message id. @type {Map<number, ReturnType<typeof setTimeout>>} */
  const watched = new Map();
  /** The timer on the next slice of work a call left (`MORE`): armed by every message that says more is coming, ended by a slice that says no more, so a slice after the first that hangs is lost as a call is. @type {ReturnType<typeof setTimeout> | null} */
  let sliceWatch = null;
  /** Milliseconds from starting a worker to its being ready, one per start. @type {number[]} */
  const startMs = [];
  /** @type {RunTrace[]} */
  const runs = [];
  /** The calls on the live views waiting for their answer, by message id. @type {Map<number, (r: { buf?: ArrayBuffer }) => void>} */
  const asks = new Map();
  let off = false;
  /** Whether the current worker has instantiated the wasm: a call posted before that finds no core and traps. */
  let booted = false;

  /**
   * Starts a fresh worker; `ready` answers for it at once. With `later` the start waits a task,
   * so the call that asked for it (a key's frame) is not held up by it.
   * @param {boolean=} later
   */
  function spawn(later) {
    if (off) return;
    drain();
    /** @type {(ok: boolean) => void} */
    let settle = () => {};
    ready = new Promise((res) => { settle = res; });
    if (worker) worker.terminate();
    worker = null;
    booted = false;
    if (later) setTimeout(() => start(settle), 0);
    else start(settle);
  }

  /** @param {(ok: boolean) => void} answer */
  function start(answer) {
    if (off) return answer(false);
    const t0 = now();
    // A worker that never answers must not hold the page's start: no run worker is a fallback, not a fault.
    const giveUp = setTimeout(() => answer(false), 4000);
    /** @param {boolean} ok */
    const settle = (ok) => { clearTimeout(giveUp); answer(ok); };
    try {
      const url = URL.createObjectURL(new Blob([makeSource()], { type: "text/javascript" }));
      const w = new Worker(url);
      worker = w;
      let up = false;
      w.onmessage = (e) => {
        const m = e.data;
        if (w !== worker) return;
        const answered = watched.has(m.id);
        if (answered) {
          clearTimeout(watched.get(m.id));
          watched.delete(m.id);
        }
        // the worker says in each message whether it has a slice still to do; it must come within the watchdog's time
        if (m.again) armSlices(w);
        else if (m.more) disarmSlices();
        // the worker ran this call before the slice it owes, so the slice's time counts from the answer too; a dead
        // loop is still caught, one watchdog later
        else if (answered && sliceWatch !== null) armSlices(w);
        if (m.ready) {
          up = true;
          booted = true;
          startMs.push(now() - t0);
          settle(true);
        } else if (m.more) {
          // work a call left, done in a later task inside the worker: its frame, or its trap (which costs the worker as any trap does)
          if (m.trap !== undefined) {
            const p = pending;
            pending = null;
            if (p) p.res({ failed: m.panic || m.trap });
            replace();
          } else if (m.buf instanceof ArrayBuffer) hooks.onFrame?.(m.buf);
        } else if (asks.has(m.id)) {
          const res = /** @type {(r: { buf?: ArrayBuffer }) => void} */ (asks.get(m.id));
          asks.delete(m.id);
          res(m.buf instanceof ArrayBuffer ? { buf: m.buf } : {});
          // a trap in a live call leaves the instance in doubt: it is thrown away like a run that trapped, and a run
          // out in it is answered as failed (nothing it says is heard now)
          if (m.trap !== undefined) {
            const p = pending;
            pending = null;
            if (p) p.res({ failed: m.panic || m.trap });
            replace();
          }
        } else if (pending && m.id === pending.id) {
          const p = pending;
          pending = null;
          p.trace.done = now();
          runs.push(p.trace);
          if (runs.length > 50) runs.shift();
          if (m.trap !== undefined) {
            p.res({ failed: m.panic || m.trap });
            replace();
          } else if (m.buf instanceof ArrayBuffer) p.res({ report: m.buf });
          else p.res({ failed: "the run worker refused the job" });
          void pump();
        }
      };
      w.onerror = () => {
        settle(false);
        if (w === worker) {
          drain();
          worker = null;
          const p = pending;
          pending = null;
          if (p) p.res({ failed: "the run worker stopped" });
          // One that worked and then died is replaced; one that never started is not tried again.
          if (up) spawn(true);
        }
      };
      w.postMessage({ id: 0, op: "boot", bytes: wasmBytes.slice(0) });
    } catch {
      worker = null;
      settle(false);
    }
  }

  /** Answers every call still waiting on the live views with nothing: the worker that held them is going away. */
  function drain() {
    for (const res of asks.values()) res({});
    asks.clear();
    for (const t of watched.values()) clearTimeout(t);
    watched.clear();
    disarmSlices();
  }

  /** Watches for the next slice's frame, as a call is watched. @param {Worker} w */
  function armSlices(w) {
    disarmSlices();
    sliceWatch = setTimeout(() => { if (w === worker) lost(); }, watchdogMs);
  }

  function disarmSlices() {
    if (sliceWatch !== null) clearTimeout(sliceWatch);
    sliceWatch = null;
  }

  /** Posts `m` to the worker and starts the watchdog on it: no answer in time replaces the worker. @param {any} m */
  function post(m) {
    const w = /** @type {Worker} */ (worker);
    watched.set(m.id, setTimeout(() => { if (w === worker) lost(); }, watchdogMs));
    // the worker runs this call before the slice it owes: the slice's time is counted from the later of the post and
    // the call's answer
    if (sliceWatch !== null) armSlices(w);
    w.postMessage(m);
  }

  /** The watchdog fired: the worker is replaced, the run out answers `lost`, and the page asks for a recovery job. */
  function lost() {
    const p = pending;
    pending = null;
    if (p) {
      p.trace.done = now();
      runs.push(p.trace);
      p.res({ lost: true });
    }
    replace();
    hooks.onLost?.();
    void pump();
  }

  /** Throws the worker away and starts another, after the caller has had its turn. */
  function replace() {
    drain();
    if (worker) worker.terminate();
    worker = null;
    hooks.onReplaced?.();
    spawn(true);
  }

  /**
   * Runs a job. It is posted when the worker is ready and no job is out; until then a newer job replaces it, and it
   * resolves `superseded`. Resolves when the report is back, the worker was lost or reset, or no worker is there.
   * @param {number} job
   * @param {Uint8Array} bytes
   * @returns {Promise<RunResult>}
   */
  function run(job, bytes) {
    return new Promise((res) => {
      if (next) next.res({ superseded: true });
      next = { job, bytes, res };
      void pump();
    });
  }

  /** Posts the job waiting, once the worker is ready and nothing is out. */
  async function pump() {
    if (pumping || pending || !next) return;
    pumping = true;
    const mine = epoch;
    const up = await ready;
    pumping = false;
    if (mine !== epoch || pending || !next) return;
    const n = next;
    next = null;
    if (!up || !worker) return n.res({ unavailable: true });
    const id = ++nextId;
    const trace = { job: n.job, post: now(), done: 0, cancelled: false };
    pending = { id, job: n.job, res: n.res, trace };
    post({ id, op: "runjob", args: [n.bytes] });
  }

  /**
   * A call on the live views the last job opened in this worker: the frame's bytes, or none when there is no worker (or
   * it was replaced before it answered). It does not touch the run in flight.
   * @param {string} op
   * @param {any[]} args
   * @returns {Promise<{ buf?: ArrayBuffer }>}
   */
  async function call(op, args) {
    const w = worker;
    if (!w || !booted) return {};
    const id = ++nextId;
    return new Promise((res) => {
      asks.set(id, res);
      post({ id, op, args });
    });
  }

  /** Throws the worker away (the core was restarted: whatever it ran is stale); `spawn` starts the next. */
  function reset() {
    drain();
    epoch++;
    const p = pending;
    pending = null;
    if (p) {
      p.trace.cancelled = true;
      p.res({ cancelled: true });
    }
    const n = next;
    next = null;
    if (n) n.res({ cancelled: true });
    if (worker) worker.terminate();
    worker = null;
    booted = false;
    ready = Promise.resolve(false);
  }

  return {
    spawn,
    run,
    call,
    reset,
    stop: () => { off = true; if (worker) worker.terminate(); worker = null; },
    busy: () => pending !== null,
    ready: () => ready,
    startMs,
    runs,
  };
}
