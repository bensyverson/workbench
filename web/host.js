// The browser side of the core: runs the wasm in a Worker started from a blob URL (the one way
// that works in a published artifact and from file://), copies text in and frames out, and
// keeps a per-call trace. It holds no decisions: every branch here is about the browser.
import { HEADER, REQUEST, SAVE_OUTCOME, STORE_STATUS, STRIDE, readFrame } from "./abi.js";
import { coreImports } from "./compiled.js";
import { createRunner, hostPlan } from "./runner.js";

/**
 * What `framesAskMore` needs to find a `MORE` request in a frame's bytes: the header words that size the sections before the
 * requests, and the request layout. Plain numbers, so the worker's source can carry them.
 */
const MORE_ABI = {
  header: HEADER.WORDS, winLo: HEADER.WIN_LO, winHi: HEADER.WIN_HI, nSpans: HEADER.N_SPANS, nDiags: HEADER.N_DIAGS,
  nRequests: HEADER.N_REQUESTS, spanStride: STRIDE.SPAN, diagStride: STRIDE.DIAG, requestStride: STRIDE.REQUEST, more: REQUEST.MORE,
};

/**
 * Whether a frame's bytes hold a `MORE` request: the call left work for a later task. Read from the bytes, so the worker
 * that made the frame can check it without decoding the rest. Stringified into the Worker with `makeCore`.
 * @param {ArrayBuffer} buf
 * @returns {boolean}
 */
export function framesAskMore(buf) {
  const a = MORE_ABI;
  const w = new Uint32Array(buf);
  if (w.length < a.header) return false;
  let at = a.header + (w[a.winHi] - w[a.winLo] + 1) + w[a.nSpans] * a.spanStride + w[a.nDiags] * a.diagStride;
  for (let i = 0; i < w[a.nRequests]; i++, at += a.requestStride) if (w[at] === a.more) return true;
  return false;
}

/** The least time between two heartbeats a worker posts to the page: a few a second, far inside the runner's watchdog. */
export const BEAT_MS = 250;

/**
 * The worker's side of the core's `beat` import: posts `{ beat: true }` at most once a `BEAT_MS`, so a run's heartbeat
 * (every `BEAT_STEPS` steps, however fast they go) reaches the page a few times a second. Stringified into the Worker.
 * @param {(m: { beat: true }) => void} post
 * @param {() => number} now milliseconds
 */
export function makeBeat(post, now) {
  const every = BEAT_MS;
  let last = -Infinity;
  return () => {
    const t = now();
    if (t - last < every) return;
    last = t;
    post({ beat: true });
  };
}

/**
 * The core's driver. It is stringified into the Worker, so it must stay one self-contained
 * function: no names from outside, no imports.
 * @param {any} x the wasm instance's exports
 */
export function makeCore(x) {
  const now = () => performance.timeOrigin + performance.now();
  /** Writes UTF-16 units into wasm memory; returns [pointer, units]. */
  const putUnits = (/** @type {string} */ s) => {
    const n = s.length;
    if (n === 0) return [0, 0];
    const p = x.alloc(n * 2);
    const v = new Uint16Array(x.memory.buffer, p, n);
    for (let i = 0; i < n; i++) v[i] = s.charCodeAt(i);
    return [p, n];
  };
  const putBytes = (/** @type {Uint8Array} */ b) => {
    if (b.length === 0) return [0, 0];
    const p = x.alloc(b.length);
    new Uint8Array(x.memory.buffer, p, b.length).set(b);
    return [p, b.length];
  };
  const free = (/** @type {number} */ p, /** @type {number} */ bytes) => { if (bytes) x.dealloc(p, bytes); };
  const withUnits = (/** @type {string} */ s, /** @type {(p: number, n: number) => number} */ f) => {
    const [p, n] = putUnits(s);
    try { return f(p, n); } finally { free(p, n * 2); }
  };
  // The browser's own clock and zone for the run worker's session (`[host.date]`): told before every job, frame and event, so a
  // run's `WallTime` follows the person's clock and the session logs only a drift. East of UTC is positive.
  const tellWall = () => {
    if (typeof x.live_wall !== "function") return; // a core older than the page's modules knows no clock
    x.live_wall(Date.now(), -new Date().getTimezoneOffset());
  };
  const calls = {
    init: () => x.init(),
    // a set of several texts as `encodeOpen` writes it (the core's `wb_abi::Open`)
    loadTexts: (/** @type {Uint8Array} */ open, /** @type {number} */ t) => {
      const [p, n] = putBytes(open);
      try { return x.load_texts(p, n, t); } finally { free(p, n); }
    },
    edit: (/** @type {number} */ a, /** @type {number} */ b, /** @type {string} */ s, /** @type {number} */ t) =>
      withUnits(s, (p, n) => x.edit(a, b, p, n, t)),
    replace: (/** @type {string} */ s, /** @type {number} */ caret, /** @type {number} */ t) =>
      withUnits(s, (p, n) => x.replace_text(p, n, caret, t)),
    undo: (/** @type {number} */ t) => x.undo(t),
    redo: (/** @type {number} */ t) => x.redo(t),
    compose: (/** @type {number} */ on, /** @type {number} */ t) => x.compose(on, t),
    tick: (/** @type {number} */ t) => x.tick(t),
    window: (/** @type {number} */ lo, /** @type {number} */ hi) => x.set_window(lo, hi),
    event: (/** @type {number} */ node, /** @type {number} */ kind, /** @type {number} */ value, /** @type {number} */ t) =>
      x.event(node, kind, value, t),
    bundle: (/** @type {Uint8Array} */ wasm) => {
      const [p, n] = putBytes(wasm);
      try { return x.bundle(p, n); } finally { free(p, n); }
    },
    notice: (/** @type {string} */ message) => {
      const [p, n] = putBytes(new TextEncoder().encode(message));
      try { return x.panic_notice(p, n); } finally { free(p, n); }
    },
    stopped: (/** @type {string} */ message) => {
      const [p, n] = putBytes(new TextEncoder().encode(message));
      try { return x.stopped_notice(p, n); } finally { free(p, n); }
    },
    // The run worker's job (the core's bytes, forwarded unread), and the editor core's side of its answer.
    runjob: (/** @type {Uint8Array} */ job) => {
      tellWall();
      const [p, n] = putBytes(job);
      try { return x.run_job(p, n); } finally { free(p, n); }
    },
    report: (/** @type {ArrayBuffer} */ buf) => {
      const [p, n] = putBytes(new Uint8Array(buf));
      try { return x.apply_report(p, n); } finally { free(p, n); }
    },
    runfailed: (/** @type {number} */ job, /** @type {string} */ message) => {
      const [p, n] = putBytes(new TextEncoder().encode(message));
      try { return x.run_failed(job, p, n); } finally { free(p, n); }
    },
    // The run worker's live views (the instance that ran the job): every view drawn in its pane's host, an event on a node a
    // view made, a frame passing; and the editor core's side of a Grip's release, one edit it applies as a step of its own.
    liveshow: (/** @type {number} */ index) => x.live_show(index),
    liveevent: (/** @type {Uint8Array} */ ev) => {
      tellWall();
      const [p, n] = putBytes(ev);
      try { return x.live_event(p, n); } finally { free(p, n); }
    },
    // the files of one pick or drop for the `.file` Control `control`, named by the element `node` (`[host.file-control]`)
    livefiles: (/** @type {number} */ node, /** @type {string} */ control, /** @type {{ name: string, type: string, bytes: Uint8Array }[]} */ files) => {
      if (typeof x.live_files !== "function") return 0; // a core older than the page's modules takes no file
      tellWall();
      const text = (/** @type {string} */ s) => new TextEncoder().encode(s);
      for (const f of files) {
        const [p, n] = putBytes(text(f.name));
        const [q, m] = putBytes(text(f.type));
        const [r, o] = putBytes(f.bytes);
        try { x.live_file_add(p, n, q, m, r, o); } finally { free(p, n); free(q, m); free(r, o); }
      }
      const [p, n] = putBytes(text(control));
      try { return x.live_files(node, p, n); } finally { free(p, n); }
    },
    // where the page runs and what it denies, for the run worker's session (`wb run --deny` on the page)
    livehost: (/** @type {string} */ place, /** @type {string} */ deny) => {
      if (typeof x.live_host !== "function") return 0; // a core older than the page's modules knows no place
      const [p, n] = putBytes(new TextEncoder().encode(place));
      const [q, m] = putBytes(new TextEncoder().encode(deny));
      try { return x.live_host(p, n, q, m); } finally { free(p, n); free(q, m); }
    },
    // a book link's command for the run worker (a `wb:` URL the editor core resolved): a control played, an action, the clock
    livebook: (/** @type {string} */ url) => {
      tellWall();
      const [p, n] = putBytes(new TextEncoder().encode(url));
      try { return x.live_book(p, n); } finally { free(p, n); }
    },
    // a pointer-up with the page's viewport (`encodeSeen`): a release off the page cancels
    liveeventseen: (/** @type {Uint8Array} */ ev, /** @type {Uint8Array} */ seen) => {
      tellWall();
      const [p, n] = putBytes(ev);
      const [q, m] = putBytes(seen);
      try { return x.live_event_seen(p, n, q, m); } finally { free(p, n); free(q, m); }
    },
    // the page's widths for the strings a panel asked it to measure (a `MEASURE` request's answer)
    livemeasured: (/** @type {Uint8Array} */ answer) => {
      const [p, n] = putBytes(answer);
      try { return x.live_measured(p, n); } finally { free(p, n); }
    },
    // the page's answer to a GPU read, or the log of a program that did not build (a `GpuAnswer`)
    livegpu: (/** @type {Uint8Array} */ answer) => {
      const [p, n] = putBytes(answer);
      try { return x.live_gpu_answered(p, n); } finally { free(p, n); }
    },
    // the run worker's frame loop ticking (the page's clock), and the next slice of work a call left
    liveframe: (/** @type {number} */ wallMs) => { tellWall(); return x.live_frame(wallMs); },
    livecontinue: () => x.live_continue(),
    // the audio device's pull (blocks it wants) and its underruns so far
    liveaudiopull: (/** @type {number} */ blocks) => { tellWall(); return x.live_audio_pull(blocks); },
    liveaudiounder: (/** @type {number} */ total) => x.live_audio_underruns(total),
    // a download's outcome for the run worker, which asked for it. The clock is told first: a dialog can take a long
    // time, and the outcome step must read the person's own time, not the last event's (qPFO1c).
    livesaved: (/** @type {number} */ tag, /** @type {number} */ outcome, /** @type {string} */ code) => {
      tellWall();
      const [p, n] = putBytes(new TextEncoder().encode(code));
      try { return x.saved(tag, outcome, p, n); } finally { free(p, n); }
    },
    // a picture the run worker asked to be decoded or encoded, as the browser's codecs made it
    livepictured: (/** @type {number} */ tag, /** @type {number} */ outcome, /** @type {number} */ width, /** @type {number} */ height, /** @type {Uint8Array} */ data) => {
      if (typeof x.live_pictured !== "function") return 0; // a core older than the page's modules asks for none
      const [p, n] = putBytes(data);
      try { return x.live_pictured(tag, outcome, width, height, p, n); } finally { free(p, n); }
    },
    // what happened to a fetch (web/fetch.js), as JSON, and the response's body
    livefetched: (/** @type {number} */ tag, /** @type {string} */ reply, /** @type {Uint8Array} */ body) => {
      if (typeof x.live_keyed !== "function") return 0; // a core older than the page's modules asks for none
      tellWall();
      const [p, n] = putBytes(new TextEncoder().encode(reply));
      const [q, m] = putBytes(body);
      try { return x.live_fetched(tag, p, n, q, m); } finally { free(p, n); free(q, m); }
    },
    // whether the page holds the key a fetch waits for (web/secrets.js): 1 or 0, never the value
    livekeyed: (/** @type {number} */ tag, /** @type {number} */ held) => {
      if (typeof x.live_keyed !== "function") return 0; // a core older than the page's modules asks for none
      tellWall();
      return x.live_keyed(tag, held);
    },
    // what was said of a Program's ask (web/model.js) or tool call (web/tools.js), as JSON for the core to read
    liveperformed: (/** @type {number} */ tag, /** @type {string} */ reply) => {
      if (typeof x.live_performed !== "function") return 0; // a core older than the page's modules asks for none
      tellWall();
      const [p, n] = putBytes(new TextEncoder().encode(reply));
      try { return x.live_performed(tag, p, n); } finally { free(p, n); }
    },
    // what a server lists, asked ahead of a tool call (web/tools.js)
    livelisted: (/** @type {number} */ tag, /** @type {string} */ reply) => {
      if (typeof x.live_listed !== "function") return 0; // a core older than the page's modules asks for none
      tellWall();
      const [p, n] = putBytes(new TextEncoder().encode(reply));
      try { return x.live_listed(tag, p, n); } finally { free(p, n); }
    },
    // what the page keeps for a run's `persist` values (web/keep.js), or that it could not read it
    livekept: (/** @type {number} */ status, /** @type {Uint8Array} */ found) => {
      if (typeof x.live_kept !== "function") return 0; // a core older than the page's modules keeps nothing
      tellWall();
      const [p, n] = putBytes(found);
      try { return x.live_kept(status, p, n); } finally { free(p, n); }
    },
    // whether a write a request waits on was stored (`why` empty), or why not
    livekeptsaved: (/** @type {number} */ seq, /** @type {string} */ why) => {
      if (typeof x.live_kept_saved !== "function") return 0; // a core older than the page's modules asks for none
      const [p, n] = putBytes(new TextEncoder().encode(why));
      try { return x.live_kept_saved(seq, p, n); } finally { free(p, n); }
    },
    // what the run has yet to say it keeps, asked at once: the page is being hidden
    livekeep: () => (typeof x.live_keep === "function" ? x.live_keep() : 0),
    // the editor core's side of the page core's words: a storage answer, a download's outcome, and what the run worker said
    stored: (/** @type {number} */ tag, /** @type {number} */ status, /** @type {Uint8Array} */ found) => {
      const [p, n] = putBytes(found);
      try { return x.stored(tag, status, p, n); } finally { free(p, n); }
    },
    // a download's outcome for the editor core. The clock is told first, as `livesaved` tells it (qPFO1c): with no
    // run worker the editor core ran the job itself, so this word can carry the run's answer after a long dialog.
    saved: (/** @type {number} */ tag, /** @type {number} */ outcome, /** @type {string} */ code) => {
      tellWall();
      const [p, n] = putBytes(new TextEncoder().encode(code));
      try { return x.saved(tag, outcome, p, n); } finally { free(p, n); }
    },
    mark: (/** @type {string} */ file, /** @type {number} */ start, /** @type {number} */ end, /** @type {number} */ hash) => {
      const [p, n] = putBytes(new TextEncoder().encode(file));
      try { return x.mark(p, n, start, end, hash); } finally { free(p, n); }
    },
    atstep: (/** @type {number} */ step, /** @type {number} */ moves) => x.at_step(step, moves),
    logtail: (/** @type {Uint8Array} */ bytes) => {
      const [p, n] = putBytes(bytes);
      try { return x.log_tail(p, n); } finally { free(p, n); }
    },
    runslots: (/** @type {Uint8Array} */ bytes) => {
      const [p, n] = putBytes(bytes);
      try { return x.run_slots(p, n); } finally { free(p, n); }
    },
    openfile: (/** @type {string} */ label, /** @type {string} */ path, /** @type {number} */ pkg) => {
      const [p, n] = putBytes(new TextEncoder().encode(label));
      const [q, m] = putBytes(new TextEncoder().encode(path));
      try { return x.open_file(p, n, q, m, pkg); } finally { free(p, n); free(q, m); }
    },
    chromeevent: (/** @type {Uint8Array} */ bytes, /** @type {number} */ t) => {
      const [p, n] = putBytes(bytes);
      try { return x.chrome_event(p, n, t); } finally { free(p, n); }
    },
    // a fetch the run worker hands over for performing: remembered before anything performs it (0: perform it)
    handed: (/** @type {Uint8Array} */ bytes) => {
      const [p, n] = putBytes(bytes);
      try { return x.handed(p, n); } finally { free(p, n); }
    },
    runlost: () => x.run_lost(),
    runreplaced: () => x.run_replaced(),
    rungaveup: () => x.run_gave_up(),
    // a job the run worker's queue dropped as made for a worker since thrown away
    rundropped: (/** @type {number} */ job, /** @type {number} */ replaced, /** @type {number} */ t) => x.run_dropped(job, replaced, t),
    // a live frame's commits, as the bytes the run worker wrote (`wb_abi::encode_commits`): the page never reads them
    commit: (/** @type {Uint8Array} */ bytes, /** @type {number} */ moves, /** @type {number} */ t) => {
      const [p, n] = putBytes(bytes);
      try { return x.commit(p, n, moves, t); } finally { free(p, n); }
    },
    // why the run worker could not do a book link (a `BOOK_REFUSED` request): the editor core's Book pane says it
    bookrefused: (/** @type {string} */ message) => {
      const [p, n] = putBytes(new TextEncoder().encode(message));
      try { return x.book_refused(p, n, 0); } finally { free(p, n); }
    },
    // The in-page agent (web/agent.js forwards): `sample`'s resolution, the model's call of the one tool (its code in; the core's
    // frame out, and the result text read after it), and how `sample` ended.
    agentenable: (/** @type {number} */ on) => x.agent_enable(on),
    agenttext: (/** @type {number} */ id, /** @type {string} */ s) => {
      const [p, n] = putBytes(new TextEncoder().encode(s));
      try { return x.agent_text(id, p, n); } finally { free(p, n); }
    },
    agenttool: (/** @type {number} */ id, /** @type {string} */ code, /** @type {number} */ t) => {
      const [p, n] = putBytes(new TextEncoder().encode(code));
      try { return x.agent_tool(id, p, n, t ?? 0); } finally { free(p, n); }
    },
    agentdone: (/** @type {number} */ id, /** @type {string} */ s, /** @type {number} */ truncated) => {
      const [p, n] = putBytes(new TextEncoder().encode(s));
      try { return x.agent_done(id, p, n, truncated, 0); } finally { free(p, n); }
    },
    agentfailed: (/** @type {number} */ id, /** @type {string} */ code, /** @type {string} */ reason, /** @type {string} */ s) => {
      const [p, n] = putBytes(new TextEncoder().encode(code));
      const [q, m] = putBytes(new TextEncoder().encode(reason));
      const [r, o] = putBytes(new TextEncoder().encode(s));
      try { return x.agent_failed(id, p, n, q, m, r, o, 0); } finally { free(p, n); free(q, m); free(r, o); }
    },
    agentstop: (/** @type {number} */ t) => x.agent_stop(t),
    agentundo: (/** @type {number} */ t) => x.agent_undo(t),
    ping: () => 0,
    crash: () => x.crash_for_test(),
    text: () => {
      const n = x.text_units();
      return n * 2;
    },
  };
  /** Whether a loop of `continueLater` is out. */
  let looping = false;
  const panicMessage = () => {
    try {
      const n = x.panic_len();
      return n ? new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.panic_ptr(), n)) : "";
    } catch { return ""; }
  };
  return {
    /** Runs one call; the result is the frame's bytes (copied out), or a number for none or an error. */
    run(/** @type {string} */ op, /** @type {any[]} */ args) {
      const t = { wrecv: now(), wdone: 0, wsend: 0 };
      const f = /** @type {Record<string, (...a: any[]) => number>} */ (calls)[op];
      if (!f) throw new Error("unknown op " + op);
      const len = f(...args);
      t.wdone = now();
      const buf = len > 0 ? x.memory.buffer.slice(x.frame_ptr(), x.frame_ptr() + len) : len;
      t.wsend = now();
      // the tool's result, which the frame does not carry
      const result = op === "agenttool" ? new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.agent_result_ptr(), x.agent_result_len())) : undefined;
      // a live call that left work says so, and the caller sees to it (`continueLater`)
      return { buf, t, result, more: op.startsWith("live") && buf instanceof ArrayBuffer && framesAskMore(buf) };
    },
    /**
     * Does the work a call left, one slice a task, each slice's frame handed to `post` as `{ more: true, buf }`, until a
     * frame asks for no more. A task of its own, so a job or an event that arrived meanwhile is served first. A slice that
     * throws is posted as a trap and ends the loop.
     * @param {(m: any, transfer?: any[]) => void} post
     */
    continueLater(post) {
      // one loop at a time: every call that leaves work asks, and a second loop would only post each slice's frame twice
      if (looping) return;
      looping = true;
      const slice = () => {
        setTimeout(() => {
          try {
            const r = this.run("livecontinue", []);
            // every slice posts, frame or none: the page's watch on the next one is re-armed or ended by it
            if (r.buf instanceof ArrayBuffer) post({ more: true, buf: r.buf, t: r.t, again: !!r.more }, [r.buf]);
            else post({ more: true, t: r.t, again: !!r.more });
            if (r.more) slice();
            else looping = false;
          } catch (err) {
            looping = false;
            post({ more: true, trap: String((err && /** @type {Error} */ (err).message) || err), kind: err && /** @type {Error} */ (err).name, panic: this.panicMessage() });
          }
        }, 0);
      };
      slice();
    },
    panicMessage,
  };
}

/** The Worker's whole source: the driver and a message loop. */
function workerSource() {
  return `const MORE_ABI = ${JSON.stringify(MORE_ABI)};
const BEAT_MS = ${BEAT_MS};
${framesAskMore.toString()}
${makeBeat.toString()}
${makeCore.toString()}
${coreImports.toString()}
let core = null;
onmessage = async (e) => {
  const m = e.data;
  try {
    if (m.op === "boot") {
      let exports = null;
      // the run's heartbeat: the page's watchdog counts silence, and a working run is never silent long
      const beat = makeBeat((msg) => postMessage(msg), () => performance.now());
      const { instance } = await WebAssembly.instantiate(m.bytes, coreImports(() => exports, beat));
      exports = instance.exports;
      core = makeCore(instance.exports);
      if (m.host) core.run("livehost", [m.host.place, m.host.deny]);
      postMessage({ id: m.id, ready: true });
      return;
    }
    const r = core.run(m.op, m.args);
    // again: a slice is still to come, which the page watches for as it does a call's answer
    if (r.buf instanceof ArrayBuffer) postMessage({ id: m.id, buf: r.buf, t: r.t, result: r.result, again: !!r.more }, [r.buf]);
    else postMessage({ id: m.id, buf: r.buf, t: r.t, result: r.result, again: !!r.more });
    if (r.more) core.continueLater((msg, transfer) => postMessage(msg, transfer));
  } catch (err) {
    postMessage({ id: m.id, trap: String((err && err.message) || err), kind: err && err.name, panic: core ? core.panicMessage() : "" });
  }
};`;
}

/**
 * One record of the per-call trace, in absolute milliseconds (cross-thread comparable).
 * @typedef {object} CallTrace
 * @property {string} op
 * @property {number} t0 when the user's event happened (or the call was made)
 * @property {number} post when the page posted the call
 * @property {number} wrecv when the worker started it
 * @property {number} wdone when the wasm call returned
 * @property {number} wsend when the worker posted the reply
 * @property {number} mrecv when the page received the reply
 * @property {number} dom when the page finished applying the frame
 * @property {number} bytes the frame's size
 */

/**
 * @typedef {object} CallResult
 * @property {number} code the frame's length, 0 for none, or a negative error code
 * @property {import("./abi.js").Frame | null} frame
 * @property {ArrayBuffer | null} raw the bytes of a call that answers with text, not a frame
 * @property {string=} result the text a call answers besides its frame (the agent's tool call)
 * @property {CallTrace} trace
 */

/**
 * @param {ArrayBuffer} wasmBytes
 * @param {{ onPanic: (message: string) => void, onLive?: (buf: ArrayBuffer) => void, onRunLost?: () => void, onRunReplaced?: () => void, onRunBusy?: (busy: boolean) => void }} hooks `onLive`: a frame the
 *   live views made on their own, from work a call left (`MORE`), for the page to apply as it does the answer to a call;
 *   `onRunLost`: the run worker's watchdog replaced it, so the page asks the editor core for a recovery job; `onRunReplaced`: it was replaced for any reason, so what it told the page is stale;
 *   `onRunBusy`: the run worker has owed an answer past `UPDATING_MS` (true) or owes none (false), for the views' updating mark
 */
export function createHost(wasmBytes, hooks) {
  const now = () => performance.timeOrigin + performance.now();
  /** @type {Worker | null} */
  let worker = null;
  /** @type {ReturnType<typeof makeCore> | null} */
  let inline = null;
  let nextId = 0;
  let generation = 0;
  /** @type {Map<number, { res: (m: any) => void, gen: number }>} */
  const waiting = new Map();
  /** @type {CallTrace[]} */
  const ring = [];

  /** True from the moment a core is being started until it can take calls: a call then has no core to reach. */
  let starting = false;

  /** The run worker: it starts beside the core so a settle finds it warm. */
  const runner = createRunner(workerSource, wasmBytes, { onFrame: (buf) => hooks.onLive?.(buf), onLost: () => hooks.onRunLost?.(), onReplaced: () => hooks.onRunReplaced?.(), onBusy: (on) => hooks.onRunBusy?.(on) });

  async function start() {
    generation++;
    starting = true;
    try {
      runner.spawn();
      await startCore();
    } finally {
      starting = false;
    }
  }

  /**
   * Runs a job the core asked for, off the worker that serves typing. With no run worker the
   * editor core runs it itself (the same wasm), as it must where there is no Worker at all.
   * @param {number} job
   * @param {Uint8Array} bytes
   * @param {number=} made the run workers thrown away that the core had heard of when it made the job
   * @returns {Promise<import("./runner.js").RunResult>}
   */
  async function run(job, bytes, made) {
    // Job numbers restart with the core, so an answer for a job of a core that has since been
    // replaced must say nothing: a `runfailed` for it could stop the new core's job of that number.
    const mine = generation;
    const r = await runner.run(job, bytes, made);
    if (mine !== generation) return { cancelled: true };
    if (!r.unavailable) {
      liveOn = "runner";
      return r;
    }
    liveOn = "core";
    const c = await call("runjob", [bytes]);
    if (mine !== generation) return { cancelled: true };
    if (c.raw) return { report: c.raw };
    return { failed: "the run could not start" };
  }

  /** Where the last job's live views are: the run worker, or (no worker) the editor core's own instance, which ran it. */
  let liveOn = "runner";

  /**
   * A call on the run worker's session (`liveshow`, `livechoose`, `liveevent`, `liveframe`): the frame's bytes, or null
   * when there are none, the run worker is gone or the core was replaced meanwhile.
   * @param {string} op
   * @param {any[]} args
   * @returns {Promise<ArrayBuffer | null>}
   */
  async function live(op, args) {
    const mine = generation;
    const buf = liveOn === "runner" ? (await runner.call(op, args)).buf : (await call(op, args)).raw;
    return mine === generation && buf instanceof ArrayBuffer ? buf : null;
  }

  async function startCore() {
    /** The boot answer when the worker trapped it: the engine refused the core's bytes themselves. @type {{ trap?: string, panic?: string } | null} */
    let bootTrap = null;
    let booted = false;
    try {
      const url = URL.createObjectURL(new Blob([workerSource()], { type: "text/javascript" }));
      const w = new Worker(url);
      w.onmessage = (e) => {
        const p = waiting.get(e.data.id);
        if (p) { waiting.delete(e.data.id); p.res(e.data); }
      };
      w.onerror = () => { /* a start failure surfaces as the boot call never answering; see below */ };
      worker = w;
      const m = await Promise.race([
        rawCall("boot", [], { bytes: wasmBytes.slice(0) }),
        new Promise((_, rej) => setTimeout(() => rej(new Error("worker did not start")), 4000)),
      ]);
      if (m && m.trap !== undefined) bootTrap = m;
      else booted = true;
    } catch {
      // No Worker (or no blob workers, or it never answered): fall through to the main-thread driver below.
    }
    if (bootTrap) {
      // The worker took the core's bytes and the engine refused them: the inline driver would be refused the
      // same bytes, so this is the page's failure to say, not a reason to fall back. Thrown so the page's start
      // (boot.js's `main().catch`) shows it, instead of the page going on with a core that never loaded, trapping
      // on every call and restarting workers until it gives up (leaf ykJ6F5).
      if (worker) worker.terminate();
      worker = null;
      throw new Error(bootTrap.panic || bootTrap.trap);
    }
    if (booted) return;
    {
      worker = null;
      /** @type {any} */ let exports = null;
      const { instance } = await WebAssembly.instantiate(wasmBytes, coreImports(() => exports));
      exports = instance.exports;
      inline = makeCore(instance.exports);
      inline.run("livehost", [hostPlan().place, hostPlan().deny]);
    }
  }

  /** @param {string} op @param {any[]} args @param {object=} extra */
  function rawCall(op, args, extra) {
    return new Promise((res) => {
      const id = ++nextId;
      waiting.set(id, { res, gen: generation });
      /** @type {Worker} */ (worker).postMessage({ id, op, args, ...extra });
    });
  }

  /**
   * Calls the core. `t0` is when the user's event happened, for the trace.
   * @param {string} op
   * @param {any[]} args
   * @param {number=} t0
   * @returns {Promise<CallResult>}
   */
  async function call(op, args, t0) {
    const post = now();
    /** @type {CallTrace} */
    const trace = { op, t0: t0 ?? post, post, wrecv: 0, wdone: 0, wsend: 0, mrecv: 0, dom: 0, bytes: 0 };
    const myGeneration = generation;
    // A timer the old core asked for can fire mid-restart; the new core has no document yet, so the call is dropped.
    if (starting) return { code: -99, frame: null, raw: null, trace };
    let m;
    if (inline) {
      try {
        const r = inline.run(op, args);
        m = { buf: r.buf, t: r.t, result: r.result };
        if (r.more) inline.continueLater((msg) => { if (generation === myGeneration && msg.buf) hooks.onLive?.(msg.buf); });
      } catch (err) {
        m = { trap: String((err && /** @type {Error} */ (err).message) || err), kind: err && /** @type {Error} */ (err).name, panic: inline.panicMessage() };
      }
    } else {
      m = await rawCall(op, args);
    }
    if (myGeneration !== generation) return { code: -99, frame: null, raw: null, trace };
    trace.mrecv = now();
    if (m.trap !== undefined) {
      // The engine's own call stack (about 1 MB) ran out before the core's: a depth trap, not a bug in the page.
      const overflow = m.kind === "RangeError" && /call stack/i.test(m.trap);
      hooks.onPanic(overflow ? `depth trap: the call stack ran out (${m.trap})` : m.panic || m.trap);
      return { code: -99, frame: null, raw: null, trace };
    }
    Object.assign(trace, m.t);
    if (m.buf instanceof ArrayBuffer) {
      trace.bytes = m.buf.byteLength;
      if (op === "text" || op === "runjob" || op.startsWith("live")) return { code: m.buf.byteLength, frame: null, raw: m.buf, trace };
      try {
        return { code: m.buf.byteLength, frame: readFrame(m.buf), raw: null, trace, result: m.result };
      } catch (err) {
        // Bytes the page cannot read mean the core is not what the page was built for, or is broken: a fault, handled as a panic is.
        hooks.onPanic(`the core sent a frame the page cannot read (${err && /** @type {Error} */ (err).message})`);
        return { code: -99, frame: null, raw: null, trace };
      }
    }
    return { code: m.buf, frame: null, raw: null, trace };
  }

  /** Throws the old core away and starts a fresh one. */
  async function restart() {
    if (worker) worker.terminate();
    worker = null;
    inline = null;
    for (const p of waiting.values()) p.res({ trap: "restarted", panic: "" });
    waiting.clear();
    runner.reset();
    await start();
  }

  /** @param {CallTrace} t */
  function record(t) {
    t.dom = now();
    ring.push(t);
    if (ring.length > 200) ring.shift();
  }

  const pct = (/** @type {number[]} */ a, /** @type {number} */ p) =>
    a.length ? a.slice().sort((x, y) => x - y)[Math.min(a.length - 1, Math.floor((a.length * p) / 100))] : NaN;

  /** Median and p95 of each leg for the last `n` calls of `op`. */
  function summary(op = "edit", n = 50) {
    const rows = ring.filter((r) => r.op === op && r.wrecv).slice(-n);
    const leg = (/** @type {(r: CallTrace) => number} */ f) => {
      const v = rows.map(f);
      return { median: pct(v, 50), p95: pct(v, 95) };
    };
    return {
      op,
      calls: rows.length,
      eventToPost: leg((r) => r.post - r.t0),
      toWorker: leg((r) => r.wrecv - r.post),
      wasm: leg((r) => r.wdone - r.wrecv),
      copyOut: leg((r) => r.wsend - r.wdone),
      fromWorker: leg((r) => r.mrecv - r.wsend),
      applyFrame: leg((r) => r.dom - r.mrecv),
      eventToDom: leg((r) => r.dom - r.t0),
      frameBytes: pct(rows.map((r) => r.bytes), 50),
    };
  }

  return { start, call, restart, record, summary, trace: ring, pending: () => waiting.size, run, live, runner };
}

/**
 * The host's own save, where the page runs inside one that offers it (a published artifact's
 * viewer refuses a link's `download`): `{ save({ filename, data }) }`, once it resolves.
 * @type {{ save: (r: { filename: string, data: Blob }) => Promise<unknown> } | null}
 */
let saver = null;

/**
 * Asks the host for its save. It answers late (up to 10 s) and never within the script's first
 * run, so nothing waits on it: a download before it resolves, and any page without a host,
 * takes the plain link.
 */
export function probeDownloads() {
  try {
    const asked = /** @type {any} */ (globalThis).claude?.use?.("downloads");
    if (asked && typeof asked.then === "function") {
      asked.then((/** @type {any} */ ns) => { if (ns && typeof ns.save === "function") saver = ns; }, () => {});
    }
  } catch { /* no host: the plain link */ }
}

/**
 * Offers a file: through the host's save when it resolved, else the browser's download. Call it
 * from the viewer's click. Resolves to how it came out (`outcome` a `SAVE_OUTCOME`, `code` the host's reason when it
 * refused) and what to tell the person (`message`, "" when nothing is to be said); a save the host declines is an answer,
 * not an error.
 * @param {string} name
 * @param {Uint8Array} bytes
 * @param {string} type
 * @returns {Promise<{ outcome: number, code: string, message: string }>}
 */
export async function offer(name, bytes, type) {
  if (saver) {
    try {
      await saver.save({ filename: name, data: new Blob([/** @type {BlobPart} */ (bytes)], { type }) });
      return { outcome: SAVE_OUTCOME.SAVED, code: "", message: "" };
    } catch (e) {
      const code = String((e && /** @type {any} */ (e).code) || "");
      const message = code === "declined" ? `${name} was not saved: the save was declined.` : `${name} was not saved (${code || (e && /** @type {Error} */ (e).message) || "unavailable"}).`;
      return { outcome: SAVE_OUTCOME.REFUSED, code: code || String((e && /** @type {Error} */ (e).message) || "unavailable"), message };
    }
  }
  plainDownload(name, bytes, type);
  return { outcome: SAVE_OUTCOME.DOWNLOADED, code: "", message: "" };
}

/**
 * The same, answering only what to tell the person.
 * @param {string} name
 * @param {Uint8Array} bytes
 * @param {string} type
 * @returns {Promise<string>}
 */
export async function download(name, bytes, type) {
  return (await offer(name, bytes, type)).message;
}

/**
 * The page's storage for the core, which asks by key and bytes and holds no browser fact. An artifact may refuse it, at the
 * access, at a read or at a write; the first refusal is remembered, so the rest of the visit answers `REFUSED` without
 * trying again, and the core keeps what it has in memory. A value the page did not write is missing, not a refusal.
 * @param {{ localStorage?: Storage | null }} [host]
 */
export function createStorage(host = globalThis) {
  let refused = false;
  const empty = new Uint8Array(0);
  /** @returns {Storage} */
  const area = () => {
    const a = host.localStorage;
    if (!a) throw new Error("no storage");
    return a;
  };
  return {
    /** @param {string} key @returns {{ status: number, bytes: Uint8Array }} */
    get(key) {
      if (refused) return { status: STORE_STATUS.REFUSED, bytes: empty };
      let text;
      try {
        text = area().getItem(key);
      } catch {
        refused = true;
        return { status: STORE_STATUS.REFUSED, bytes: empty };
      }
      if (text === null) return { status: STORE_STATUS.MISSING, bytes: empty };
      try {
        const bin = atob(text);
        const bytes = new Uint8Array(bin.length);
        for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
        return { status: STORE_STATUS.FOUND, bytes };
      } catch {
        return { status: STORE_STATUS.MISSING, bytes: empty };
      }
    },
    /** @param {string} key @param {Uint8Array} bytes @returns {boolean} whether it was kept */
    set(key, bytes) {
      if (refused) return false;
      try {
        let bin = "";
        for (const b of bytes) bin += String.fromCharCode(b);
        area().setItem(key, btoa(bin));
        return true;
      } catch {
        refused = true;
        return false;
      }
    },
    refused: () => refused,
  };
}

/** @param {string} name @param {Uint8Array} bytes @param {string} type */
function plainDownload(name, bytes, type) {
  const url = URL.createObjectURL(new Blob([/** @type {BlobPart} */ (bytes)], { type }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10000);
}
