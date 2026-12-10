// Where the page keeps a Program's `persist` values (bench/HOST.md `[host.store-places]`): a published artifact's `db`,
// under the person's own path, so they follow the person across browsers; a plain page the browser's own storage, on its
// origin. The core says what to keep and when; this holds no decision about the values, only about the browser: it reads
// each document, writes them, and never takes a store it could not read for an empty one.
import { STORE_STATUS } from "./abi.js";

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
  /** Each document's write: what waits, whether one is out, when the last went. @type {Map<string, { text: string | null, busy: boolean, at: number, timer: any }>} */
  const writes = new Map();
  let said = false;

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
    const user = await host.claude.use("user");
    const id = user ? await user.id() : null;
    if (!db || !id) throw new Error("no store for this person");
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
        const tooLate = new Promise((_, refuse) => { late = setTimer(() => refuse(new Error("the store did not answer")), KEEP_LOAD_MS); });
        try { all = await Promise.race([readArtifact(), tooLate]); }
        finally { clearTimer(late); }
      }
      for (const [program, text] of latest) all[program] = JSON.parse(text);
      return { status: STORE_STATUS.FOUND, bytes: new TextEncoder().encode(JSON.stringify(all)) };
    } catch {
      return { status: STORE_STATUS.REFUSED, bytes: new Uint8Array(0) };
    }
  }

  /** @param {unknown} e */
  function failed(e) {
    if (said) return;
    said = true;
    const why = String((e && /** @type {any} */ (e).code) || (e && /** @type {Error} */ (e).message) || "unavailable");
    say(`Your values could not be kept (${why}).`);
  }

  /** Writes what waits for `program`, when nothing is out for it and it was not just written. @param {string} program */
  function write(program) {
    const w = writes.get(program);
    if (!w || w.busy || w.text === null || w.timer !== null) return;
    const wait = w.at + KEEP_WRITE_MS - now();
    if (wait > 0) {
      w.timer = setTimer(() => { w.timer = null; write(program); }, wait);
      return;
    }
    const text = w.text;
    w.text = null;
    w.busy = true;
    w.at = now();
    void Promise.resolve()
      .then(() => collection.doc(keptDocId(program)).set({ p: program, v: text }))
      .catch(failed)
      .finally(() => { w.busy = false; write(program); });
  }

  /** Keeps `bytes`, the JSON of `program`'s document. @param {string} program @param {Uint8Array} bytes */
  function save(program, bytes) {
    const text = new TextDecoder().decode(bytes);
    latest.set(program, text);
    if (!host.claude) {
      try { host.localStorage.setItem(pathPrefix() + program, text); }
      catch (e) { failed(e); }
      return;
    }
    if (!collection) return;
    let w = writes.get(program);
    if (!w) writes.set(program, (w = { text: null, busy: false, at: -KEEP_WRITE_MS, timer: null }));
    w.text = text;
    write(program);
  }

  return { load, save };
}
