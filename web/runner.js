// The run worker: a second instance of the core's wasm that checks and runs the text of one
// settle, so a long run never stalls the worker that serves typing. A wasm loop cannot be
// preempted, so a run that an edit made stale is stopped by terminating the worker and starting
// a fresh one, off the key path. Every branch here is about the browser; what a job or a report
// holds is the core's business (the page forwards both unread).

/**
 * One run, as the page saw it, in absolute milliseconds.
 * @typedef {object} RunTrace
 * @property {number} job the core's tag for the run
 * @property {number} post when the job was posted to the run worker
 * @property {number} done when its report (or its cancellation) came back
 * @property {boolean} cancelled
 */

/**
 * What a run came to: `report` (the worker's bytes, to hand to the editor core), `failed` (the
 * worker died or refused: the message), `cancelled` (an edit came first), or `unavailable` (no
 * worker could start, so the caller runs it some other way).
 * @typedef {{ report?: ArrayBuffer, failed?: string, cancelled?: boolean, unavailable?: boolean }} RunResult
 */

/**
 * @param {() => string} makeSource the Worker's source (the same driver the editor core runs)
 * @param {ArrayBuffer} wasmBytes
 * @param {{ onFrame?: (buf: ArrayBuffer) => void }} [hooks] `onFrame`: a frame the worker made unasked, doing the work a call left (`MORE`)
 */
export function createRunner(makeSource, wasmBytes, hooks = {}) {
  const now = () => performance.timeOrigin + performance.now();
  /** @type {Worker | null} */
  let worker = null;
  /** Resolves true when the current worker has instantiated the wasm, false when none could start. @type {Promise<boolean>} */
  let ready = Promise.resolve(false);
  let nextId = 0;
  /** Counts the stops asked for, so a run still waiting for its worker to start can tell it was cancelled. */
  let epoch = 0;
  let waiting = 0;
  /** @type {{ id: number, job: number, res: (r: RunResult) => void, trace: RunTrace } | null} */
  let pending = null;
  /** Milliseconds from starting a worker to its being ready, one per start. @type {number[]} */
  const startMs = [];
  /** @type {RunTrace[]} */
  const runs = [];
  /** The calls on the live views waiting for their answer, by message id. @type {Map<number, (r: { buf?: ArrayBuffer }) => void>} */
  const asks = new Map();
  let off = false;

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
        if (m.ready) {
          up = true;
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
  }

  /** Throws the worker away and starts another, after the caller has had its turn. */
  function replace() {
    drain();
    if (worker) worker.terminate();
    worker = null;
    spawn(true);
  }

  /**
   * Runs a job. Resolves when the report is back, the run is cancelled, or no worker is there.
   * @param {number} job
   * @param {Uint8Array} bytes
   * @returns {Promise<RunResult>}
   */
  async function run(job, bytes) {
    const mine = epoch;
    waiting++;
    const up = await ready;
    waiting--;
    if (mine !== epoch) return { cancelled: true };
    if (!up || !worker) return { unavailable: true };
    const id = ++nextId;
    const trace = { job, post: now(), done: 0, cancelled: false };
    return new Promise((res) => {
      pending = { id, job, res, trace };
      /** @type {Worker} */ (worker).postMessage({ id, op: "runjob", args: [bytes] });
    });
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
    if (!w) return {};
    const id = ++nextId;
    return new Promise((res) => {
      asks.set(id, res);
      w.postMessage({ id, op, args });
    });
  }

  /** Stops the run in flight, if any. Returns whether there was one. */
  function cancel() {
    const p = pending;
    if (!p) {
      // A run that is still waiting for its worker to start has not been posted: it never will be.
      if (waiting === 0) return false;
      epoch++;
      return true;
    }
    epoch++;
    pending = null;
    p.trace.done = now();
    p.trace.cancelled = true;
    runs.push(p.trace);
    p.res({ cancelled: true });
    replace();
    return true;
  }

  /** Throws the worker away (the core was restarted: whatever it ran is stale); `spawn` starts the next. */
  function reset() {
    drain();
    epoch++;
    const p = pending;
    pending = null;
    if (p) p.res({ cancelled: true });
    if (worker) worker.terminate();
    worker = null;
    ready = Promise.resolve(false);
  }

  return {
    spawn,
    run,
    call,
    cancel,
    reset,
    stop: () => { off = true; if (worker) worker.terminate(); worker = null; },
    busy: () => pending !== null,
    ready: () => ready,
    startMs,
    runs,
  };
}
