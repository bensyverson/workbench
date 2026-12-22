// Where the page keeps a Program's `persist` values (bench/HOST.md `[host.store-places]`): a published artifact's `db`,
// under the person's own path, so they follow the person across browsers; a plain page the browser's own storage, on its
// origin. An artifact with no store for this person (a null `use`, or no id) falls back to the browser's own storage and
// says so. The core says what to keep and when; this holds no decision about the values, only about the browser: it reads
// each document, writes them, and never takes a store it could not read for an empty one.
import { STORE_STATUS } from "./abi.js";

/** How long a save the run waits on is given to be stored before it is told it was not. */
const KEEP_SAVE_MS = 10_000;
/** How long an artifact is given to hand over its store before the visit goes on without it. */
const KEEP_LOAD_MS = 10_000;
/** A document is written to an artifact's `db` at most this often (a round trip is about 300 ms). */
const KEEP_WRITE_MS = 1000;
/** What a plain page's storage keys start with, then the page's path: two files opened from disk share an origin. */
const KEEP_KEY = "wb.persist:";
/** What a document's id starts with in an artifact. */
const KEEP_DOC = "persist:";

/** A document id from a Program's name: the characters a `db` path takes, the rest written as `~<hex>`. @param {string} program */
function keptDocId(program) {
  return KEEP_DOC + program.replace(/[^A-Za-z0-9_.:@+-]/g, (c) => `~${c.codePointAt(0)?.toString(16)}`);
}

/**
 * @typedef {object} KeeperOptions
 * @property {() => number=} now
 * @property {(fn: () => void, ms: number) => any=} setTimer
 * @property {(timer: any) => void=} clearTimer
 * @property {(message: string) => void=} say a write that failed, said once
 */

/**
 * @param {any} [host] the window: `claude` in a published artifact, else `localStorage` and `location`
 * @param {KeeperOptions} [options]
 */
export function createKeeper(host = globalThis, options = {}) {
  const now = options.now ?? (() => Date.now());
  const setTimer = options.setTimer ?? ((fn, ms) => setTimeout(fn, ms));
  const clearTimer = options.clearTimer ?? ((t) => clearTimeout(t));
  const say = options.say ?? (() => {});
  /** What was saved this visit, by Program: newer than anything a read gives. @type {Map<string, string>} */
  const latest = new Map();
  /** The artifact's own collection of this person's documents, once read. @type {any} */
  let collection = null;
  /**
   * Each document's write: the text not yet written, how many sets are out, the number of the last one, when it went, the
   * timer for the next, how many failed in a row, and whether it has given up until something asks again.
   * @type {Map<string, { text: string | null, out: number, sent: number, at: number, timer: any, failures: number, stalled: boolean }>}
   */
  const writes = new Map();
  /**
   * The saves a run waits on, by Program: each is stored by the first write numbered `from` or later that succeeds.
   * @type {Map<string, { from: number, settle: (why: string) => void }[]>}
   */
  const waiting = new Map();
  /** The Programs whose last lost write was said: that Program's next successful write clears it, and another's never speaks for it. @type {Set<string>} */
  const said = new Set();
  /** Whether values are kept in the browser's own storage: a plain page from the start, or an artifact with no store for the person. */
  let local = !host.claude;
  /** Whether the artifact fell back to the browser's storage, so the person is told where values land. */
  let fellBack = false;
  let toldLocal = false;
  let timedOut = false;

  const pathPrefix = () => `${KEEP_KEY}${host.location?.pathname ?? ""}:`;

  /** A plain page's documents. @returns {Record<string, unknown>} */
  function readLocal() {
    const area = host.localStorage;
    if (!area) throw new Error("no storage");
    const prefix = pathPrefix();
    /** @type {Record<string, unknown>} */
    const all = {};
    for (let i = 0; i < area.length; i++) {
      const key = area.key(i);
      if (key?.startsWith(prefix)) all[key.slice(prefix.length)] = JSON.parse(area.getItem(key));
    }
    return all;
  }

  /** An artifact's documents. @returns {Promise<Record<string, unknown>>} */
  async function readArtifact() {
    const db = await host.claude.use("db");
    const user = db ? await host.claude.use("user") : null;
    const id = user ? await user.id() : null;
    if (!db || !id) {
      // no store for this person (a null `use`, or no id): keep in the browser's own storage, as a plain page does
      if (timedOut) throw new Error("no store for this person");
      local = true;
      fellBack = true;
      return readLocal();
    }
    const own = db.collection(`data/users/${id}`);
    const found = await own.get();
    // "nothing found" from a cached copy does not say nothing is stored
    if (found.metadata?.fromCache) throw new Error("the store did not answer");
    /** @type {Record<string, unknown>} */
    const all = {};
    for (const doc of found.docs) {
      if (!doc.id.startsWith(KEEP_DOC)) continue;
      const data = doc.data();
      all[data.p] = JSON.parse(data.v);
    }
    collection = own;
    return all;
  }

  /** The documents by Program, as the core reads them (`live_kept`); `REFUSED` when the store could not be read. */
  async function load() {
    try {
      let all;
      if (!host.claude) all = readLocal();
      else {
        /** @type {any} */
        let late;
        const tooLate = new Promise((_, refuse) => { late = setTimer(() => { timedOut = true; refuse(new Error("the store did not answer")); }, KEEP_LOAD_MS); });
        try { all = await Promise.race([readArtifact(), tooLate]); }
        finally { clearTimer(late); }
      }
      for (const [program, text] of latest) all[program] = JSON.parse(text);
      return { status: STORE_STATUS.FOUND, bytes: new TextEncoder().encode(JSON.stringify(all)) };
    } catch {
      return { status: STORE_STATUS.REFUSED, bytes: new Uint8Array(0) };
    }
  }

  /** Says once, to a person the artifact fell back for, that their values land in this browser. */
  function tellLocal() {
    if (!fellBack || toldLocal) return;
    toldLocal = true;
    say("Your values are kept in this browser only.");
  }

  /** @param {string} program @param {unknown} e */
  function failed(program, e) {
    if (said.has(program)) return;
    said.add(program);
    say(`Your values could not be kept (${whyOf(e)}).`);
  }

  /** Answers the saves of `program` that write `number` covers: stored (`why` empty), or why not. @param {string} program @param {number} number @param {string} why */
  function answer(program, number, why) {
    const rest = [];
    for (const one of waiting.get(program) ?? []) {
      if (one.from <= number) one.settle(why);
      else rest.push(one);
    }
    waiting.set(program, rest);
  }

  /** @param {unknown} e */
  const whyOf = (e) => String((e && /** @type {any} */ (e).code) || (e && /** @type {Error} */ (e).message) || "unavailable");

  /** Writes what waits for `program`, when nothing is out for it and it was not just written. @param {string} program */
  function write(program) {
    const w = writes.get(program);
    if (!w || w.out > 0 || w.text === null || w.timer !== null || w.stalled) return;
    const wait = w.at + KEEP_WRITE_MS - now();
    if (wait > 0) {
      w.timer = setTimer(() => { w.timer = null; write(program); }, wait);
      return;
    }
    send(program);
  }

  /** Sends what waits for `program` now. A text that fails stays waiting unless a later one has gone. @param {string} program */
  function send(program) {
    const w = writes.get(program);
    if (!w || w.text === null) return;
    if (w.timer !== null) clearTimer(w.timer);
    w.timer = null;
    const text = w.text;
    const number = ++w.sent;
    w.text = null;
    w.out++;
    w.at = now();
    void Promise.resolve()
      .then(() => collection.doc(keptDocId(program)).set({ p: program, v: text }))
      .then(() => { w.failures = 0; said.delete(program); answer(program, number, ""); }, (e) => {
        // `unavailable` passes: one more try. Anything else, or twice, is said and waits to be asked for
        const again = e?.code === "unavailable" && ++w.failures < 2;
        if (!again) {
          // the next value gets its own two tries
          w.failures = 0;
          failed(program, e);
          answer(program, number, whyOf(e));
        }
        if (w.text === null && number === w.sent) {
          w.text = text;
          w.stalled = !again;
        }
      })
      .finally(() => { w.out--; write(program); });
  }

  /** Writes everything that waits, without waiting for the second or for a write that is out: the page may be going. */
  function flush() {
    for (const [program, w] of writes) {
      w.stalled = false;
      send(program);
    }
  }

  /**
   * Keeps `bytes`, the JSON of `program`'s document. With `confirm`, the promise says what came of it: empty once it is
   * stored, else why it was not (a store that does not answer is one reason, so nobody waits for ever).
   * @param {string} program @param {Uint8Array} bytes @param {boolean=} confirm
   * @returns {Promise<string> | void}
   */
  function save(program, bytes, confirm) {
    const text = new TextDecoder().decode(bytes);
    latest.set(program, text);
    if (local) {
      try {
        host.localStorage.setItem(pathPrefix() + program, text);
        said.delete(program);
        tellLocal();
      } catch (e) {
        failed(program, e);
        return confirm ? Promise.resolve(whyOf(e)) : undefined;
      }
      return confirm ? Promise.resolve("") : undefined;
    }
    if (!collection) return confirm ? Promise.resolve("the store could not be read") : undefined;
    let w = writes.get(program);
    if (!w) writes.set(program, (w = { text: null, out: 0, sent: 0, at: -KEEP_WRITE_MS, timer: null, failures: 0, stalled: false }));
    w.text = text;
    w.stalled = false;
    const stored = confirm ? expect(program, w.sent + 1) : undefined;
    write(program);
    return stored;
  }

  /** What the first write of `program` numbered `from` or later comes to. @param {string} program @param {number} from @returns {Promise<string>} */
  function expect(program, from) {
    return new Promise((res) => {
      const settle = (/** @type {string} */ why) => { clearTimer(late); res(why); };
      const late = setTimer(() => {
        waiting.set(program, (waiting.get(program) ?? []).filter((one) => one.settle !== settle));
        res("the store did not answer");
      }, KEEP_SAVE_MS);
      waiting.set(program, [...(waiting.get(program) ?? []), { from, settle }]);
    });
  }

  return { load, save, flush };
}

/**
 * Keeps what waits when the page is hidden or left, the last a closing page may hear of. What the keeper holds goes at once;
 * `ask` then has the run say what it has not yet (it is asked only so often while it plays), and that goes too.
 * @param {EventTarget & { visibilityState: string }} doc
 * @param {EventTarget} win
 * @param {{ flush: () => void }} keeper
 * @param {() => Promise<unknown>} ask
 */
export function watchHiding(doc, win, keeper, ask) {
  const flush = () => {
    keeper.flush();
    ask().then(() => keeper.flush(), () => {});
  };
  doc.addEventListener("visibilitychange", () => { if (doc.visibilityState === "hidden") flush(); });
  win.addEventListener("pagehide", flush);
}
