// The run worker: a second instance of the core's wasm that holds the session (one run across settles), so a long run
// never stalls the worker that serves typing. An edit never terminates it (leaf uE2G9V): every call it answers is
// bounded, and long work runs in slices (`MORE`). Of the jobs not yet posted, the latest wins. The one termination left
// is the watchdog: a worker that owes an answer and says nothing for `WATCHDOG_MS` (no answer, no slice's frame, no
// heartbeat) is replaced, and the page's `onLost` asks the editor core for a recovery job. A long healthy call beats, so
// it is never taken for a hang (leaf UMQGmf's design doc). Every branch here is about the browser; what a job or a report holds is the core's business
// (the page forwards both unread).

/**
 * Where the page runs and what it is told to deny, for the run worker's session (`livehost`): a published artifact is the
 * page where the host gave it a `claude` object; a plain page otherwise. `?deny=<capability>` (repeatable) takes a host
 * capability away, as `wb run --deny` does (bench/HOST.md `[host.headless]`), to see a Program's offline behavior.
 * @returns {{ place: string, deny: string }}
 */
export function hostPlan() {
  const g = /** @type {any} */ (globalThis);
  const place = g.claude ? "artifact" : "page";
  const deny = typeof g.location?.search === "string" ? new URLSearchParams(g.location.search).getAll("deny").join(",") : "";
  return { place, deny };
}

/** How long a worker that owes an answer may say nothing before it is replaced: forty heartbeats (`BEAT_MS` in host.js),
 * and about six times the slowest budget-exhausting hook measured natively (design61, question 2), so a host that does not beat
 * is still served. */
export const WATCHDOG_MS = 10_000;

/** How long the worker may owe the page an answer before the page marks the views it draws as updating (`onBusy`). */
export const UPDATING_MS = 250;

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
 * `lost` (the watchdog replaced the worker: the page asks for a recovery job), `dropped` (made for a worker since thrown
 * away, so never posted: `replaced` of them by now), `cancelled` (the core restarted), or
 * `unavailable` (no worker could start, so the caller runs it some other way).
 * @typedef {{ report?: ArrayBuffer, failed?: string, superseded?: boolean, lost?: boolean, cancelled?: boolean, unavailable?: boolean, dropped?: boolean, replaced?: number }} RunResult
 */

/**
 * @param {() => string} makeSource the Worker's source (the same driver the editor core runs)
 * @param {ArrayBuffer} wasmBytes
 * @param {{ onFrame?: (buf: ArrayBuffer) => void, onLost?: () => void, onReplaced?: () => void, onBusy?: (busy: boolean) => void, watchdogMs?: number, updatingMs?: number }} [hooks]
 *   `onFrame`: a frame the worker made unasked, doing the work a call left (`MORE`); `onLost`: the watchdog replaced the
 *   worker; `onReplaced`: any worker was thrown away (a trap, the watchdog), so what it told the page (its key table, its
 *   lock) is no longer true; `onBusy`: true once one call has waited `UPDATING_MS` for its answer, false
 *   once none has (the page marks the views the worker draws): calls that overlap, each answered quickly, keep the worker
 *   owing something at every moment while a Program plays (a display frame and an audio pull), and that is not a view
 *   waiting (leaf loRuJ5); `watchdogMs` and `updatingMs` override the defaults (tests)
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
  /** The one job not yet posted: a newer one replaces it (latest wins). @type {{ job: number, bytes: Uint8Array, made: number, res: (r: RunResult) => void } | null} */
  let next = null;
  let pumping = false;
  /** How many workers were thrown away since the core started: a job made before the latest is never posted, since it
   * holds what the core had for a worker that is gone. */
  let replaced = 0;
  /** The job of the last report handed to the page while no newer job has been posted: the run worker may still hold it (the
   * report said `DEFERRED`: it waits for the store or a replay), which the page cannot read, so the editor core may still
   * have it out. Said by `takeHeld` when the worker is replaced with no run pending. @type {number | null} */
  let held = null;
  const watchdogMs = hooks.watchdogMs ?? WATCHDOG_MS;
  const updatingMs = hooks.updatingMs ?? UPDATING_MS;
  /** The calls posted and not answered, by message id, each with when it was posted: the worker owes the page each. @type {Map<number, number>} */
  const owed = new Map();
  /** Whether the worker said a slice of work a call left (`MORE`) is still to come: it owes that slice's frame. */
  let sliceOwed = false;
  /** When the work a call left began to be owed (its first `again`): the views wait on it from then until a slice says no more. */
  let sliceSince = 0;
  /** The watchdog: one timer, armed while the worker owes anything and restarted by every word it says (an answer, a
   * slice's frame, a heartbeat), so it fires on `watchdogMs` of silence, however long a healthy call runs. @type {ReturnType<typeof setTimeout> | null} */
  let silence = null;
  /** The timer that says the worker has owed an answer past `updatingMs`, and whether `onBusy(true)` was said. @type {ReturnType<typeof setTimeout> | null} */
  let busyTimer = null;
  let saidBusy = false;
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
        owed.delete(m.id);
        // the worker says in each message whether it has a slice still to do (`again`); a slice's frame that says no
        // more ends what it owes
        if (m.again) {
          if (!sliceOwed) sliceSince = performance.now();
          sliceOwed = true;
        } else if (m.more) sliceOwed = false;
        // any word is a sign of life: the watchdog counts from here
        watch(w);
        if (m.beat) return;
        // The worker took the boot bytes and the engine refused them: it will never come up, and nothing is
        // owed it. Settled here so a job is answered `unavailable` at once, not after the start's give-up timer
        // (the trap used to fall through every branch below and be dropped; leaf ykJ6F5). A slice's trap carries
        // `more` and its call's id, so it is not this.
        if (m.id === 0 && m.trap !== undefined && !m.more) { settle(false); return; }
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
          } else if (m.buf instanceof ArrayBuffer) {
            held = p.job;
            p.res({ report: m.buf });
          }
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
          thrownAway();
          if (up) spawn(true);
        }
      };
      w.postMessage({ id: 0, op: "boot", bytes: wasmBytes.slice(0), host: hostPlan() });
    } catch {
      worker = null;
      settle(false);
    }
  }

  /** Answers every call still waiting on the live views with nothing: the worker that held them is going away. */
  function drain() {
    for (const res of asks.values()) res({});
    asks.clear();
    owed.clear();
    sliceOwed = false;
    watch(null);
  }

  /** Whether the worker owes the page anything: an answer to a call or job, or a slice's frame. */
  const owing = () => owed.size > 0 || sliceOwed;

  /**
   * The worker `w` was heard from (or a call was posted to it): the watchdog starts over while it owes anything and
   * stops when it owes nothing, and the busy mark follows what is owed. `null`: the worker is going away.
   * @param {Worker | null} w
   */
  function watch(w) {
    if (silence !== null) clearTimeout(silence);
    silence = null;
    const due = w !== null && owing();
    if (due) silence = setTimeout(() => { if (w === worker) lost(); }, watchdogMs);
    mark(due);
  }

  /**
   * The busy mark follows the oldest thing owed, not whether anything is: it is said once that one has waited
   * `updatingMs`, and unsaid once nothing owed has (the late answer came, whatever quick calls are out beside it).
   * @param {boolean} due
   */
  function mark(due) {
    if (busyTimer !== null) clearTimeout(busyTimer);
    busyTimer = null;
    let oldest = Infinity;
    if (due) {
      for (const at of owed.values()) oldest = Math.min(oldest, at);
      if (sliceOwed) oldest = Math.min(oldest, sliceSince);
    }
    const left = oldest + updatingMs - performance.now();
    const late = left <= 0;
    if (late !== saidBusy) {
      saidBusy = late;
      hooks.onBusy?.(late);
    }
    if (!late && oldest !== Infinity) busyTimer = setTimeout(() => mark(owing()), left);
  }

  /**
   * Posts `m` to the worker, which then owes its answer; the watchdog counts from the later of this post and the worker's
   * last word, as the worker runs this call before a slice it owes. Safe: the page has at most a few calls out at once
   * (one a queue, one frame, one job), so posts cannot keep a silent worker alive. @param {any} m
   */
  function post(m) {
    const w = /** @type {Worker} */ (worker);
    owed.set(m.id, performance.now());
    watch(w);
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
    thrownAway();
    spawn(true);
  }

  /** A worker is gone: the job waiting was made for it, and the page is told. */
  function thrownAway() {
    replaced++;
    const n = next;
    next = null;
    if (n) n.res({ dropped: true, replaced });
    hooks.onReplaced?.();
  }

  /**
   * Runs a job. It is posted when the worker is ready and no job is out; until then a newer job replaces it, and it
   * resolves `superseded`. Resolves when the report is back, the worker was lost or reset, or no worker is there.
   * @param {number} job
   * @param {Uint8Array} bytes
   * @param {number=} made the workers thrown away that the job's maker had heard of
   * @returns {Promise<RunResult>}
   */
  function run(job, bytes, made = replaced) {
    return new Promise((res) => {
      if (made !== replaced) return res({ dropped: true, replaced });
      if (next) next.res({ superseded: true });
      next = { job, bytes, made, res };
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
    held = null;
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
    held = null;
    replaced = 0;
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
    stop: () => { off = true; drain(); if (worker) worker.terminate(); worker = null; },
    busy: () => pending !== null,
    /** The job whose report was handed on and may be held by a worker now gone, once: the page tells the editor core it died. */
    takeHeld: () => { const j = held; held = null; return j; },
    ready: () => ready,
    // The worker that is current now, or null: the page stamps a request with the worker that is current, and drops
    // an answer for one that is no longer (a fresh worker's tags restart, so an answer for the old one could answer
    // the new one's first request).
    worker: () => worker,
    startMs,
    runs,
  };
}
