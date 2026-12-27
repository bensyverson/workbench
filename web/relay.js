// Carries what one instance said to where it goes. The page reads none of it: a mark, a log tail or a slots message is
// bytes it hands to the other instance; storage, key tables, downloads and GPU requests are browser facts it carries out.
// Every branch here is about where a request goes, never about what it means.
import { MIME, PERFORMER, PICTURE_OUTCOME, REQUEST, SAVE_OUTCOME, SEVERITY } from "./abi.js";
import { INSTANCE } from "./dom.js";

/**
 * Where requests go. `core` and `live` call an op on the editor core and on the run worker's instance.
 * @typedef {object} Sinks
 * @property {(op: string, args: any[]) => unknown} core
 * @property {(op: string, args: any[]) => unknown} live
 * @property {(() => (object | null))} [worker] the page's current run worker, if the page tells the relay which one that
 *   is: a request is stamped with the worker whose frame carried it, and an answer is dropped when that worker is no
 *   longer current, because a fresh worker's tags restart and an answer for the old one could answer the new one's first request
 * @property {(instance: number, bytes: Uint8Array) => void} keys keeps an instance's key table
 * @property {{ get: (key: string) => { status: number, bytes: Uint8Array }, set: (key: string, bytes: Uint8Array) => boolean }} storage
 * @property {(name: string, bytes: Uint8Array, type: string) => Promise<{ outcome: number, code: string, message: string }>} offer
 * @property {{ decode: (bytes: Uint8Array, fit: number) => Promise<import("./pictures.js").PictureAnswer>, encode: (rgba: Uint8Array, width: number, height: number, format: number, quality: number) => Promise<import("./pictures.js").PictureAnswer> }} pictures the browser's codecs (web/pictures.js)
 * @property {(text: string) => void} say a short message over the page
 * @property {(call: string) => Promise<import("./fetch.js").Fetched>} [perform] sends a Program's fetch (web/fetch.js): the core's call in, what happened out
 * @property {(ask: import("./secrets.js").KeyAsk) => Promise<boolean>} [key] whether a key is held, the person asked where none is (web/secrets.js)
 * @property {(file: string) => void} [forgetKeys] a person opened a file of this name: keys typed for an earlier one are not its
 * @property {(call: string) => Promise<string>} [ask] makes a Program's ask of `sample` (web/model.js): the core's call in, what came of it out
 * @property {(call: string) => Promise<string>} [tool] makes a Program's tool call (web/tools.js), the same way
 * @property {(server: string) => Promise<string>} [list] what a server lists (web/tools.js): always answers
 * @property {(severity: number, line: string) => void} console prints a finding's line to the browser console
 * @property {() => void} reopened the run's views were drawn afresh (the devices' first gesture unlocks them)
 * @property {{ ask: (id: number, prompt: string, tool: string) => void, abort: (id: number) => void }} agent the in-page agent: `sample` is called, or aborted, for a request of the core's
 * @property {{ program: (id: number, glsl: string, table: Uint8Array) => void, draw: (id: number, node: number, w: number, h: number, words: Uint8Array) => void, read: (node: number, tag: number) => void }} gpu
 * @property {{ format: (rate: number, channels: number, block: number) => void, blocks: (channels: number, block: number, samples: Float32Array) => void }} audio what the run plays, and the blocks it made for the device
 * @property {{ load: () => Promise<{ status: number, bytes: Uint8Array }>, save: (program: string, bytes: Uint8Array, confirm?: boolean) => (Promise<string> | void) }} kept where the page keeps `persist` values (web/keep.js)
 */

/**
 * Prints one finding's line (the core made it, and says when) to the browser console by severity, so a harness that reads a
 * console sees the findings without reading the DOM. A note is information, so it never lands in the error channel.
 * @param {number} severity a `SEVERITY`
 * @param {string} line
 * @param {{ error: (l: string) => void, warn: (l: string) => void, info: (l: string) => void }} [to]
 */
export function tellConsole(severity, line, to = console) {
  if (severity === SEVERITY.ERROR) to.error(line);
  else if (severity === SEVERITY.WARNING) to.warn(line);
  else to.info(line);
}

/** @typedef {{ kind: number, a: number, b: number, c: number, d: number, e: number, f: number }} Req */

/**
 * The bytes of a frame's blob at a range a request named, copied; null when the range is not inside the blob (only a forged
 * or corrupt frame names one: `slice` would carry a short run on as if it were the whole).
 * @param {import("./abi.js").Frame} f
 * @param {number} at
 * @param {number} len
 * @returns {Uint8Array | null}
 */
function blobAt(f, at, len) {
  if (!(at >= 0 && len >= 0 && at + len <= f.blob.length)) return null;
  return f.blob.slice(at, at + len);
}

/**
 * Hands `use` the blob bytes at a range a request named, if they are there. Always true: the request is the relay's either way,
 * and one whose range is outside the blob is dropped.
 * @param {import("./abi.js").Frame} f
 * @param {number} at
 * @param {number} len
 * @param {(bytes: Uint8Array) => void} use
 */
function carry(f, at, len, use) {
  const bytes = blobAt(f, at, len);
  if (bytes) use(bytes);
  return true;
}

/**
 * Whether an answer still belongs to the worker the request came in from. Frames only arrive from the worker that is
 * current, so that is the stamp; an answer after that worker is gone means nothing to the worker that replaced it,
 * whose tags restart: the answer is dropped (e3B3nx).
 * @param {Sinks} to
 * @returns {() => boolean} whether the asking worker is still the page's current one
 */
function stampFrom(to) {
  const workerOf = to.worker;
  const from = workerOf?.();
  return () => !workerOf || workerOf() === from;
}

/** The media type of each download kind the core names; a kind it does not know goes as plain text. */
const MIME_TYPE = new Map(/** @type {[number, string][]} */ ([
  [MIME.HTML, "text/html"],
  [MIME.BINARY, "application/octet-stream"],
  [MIME.ZIP, "application/zip"],
]));

/**
 * A download the core asked for, and its outcome sent back to the instance that asked.
 * @param {import("./abi.js").Frame} f
 * @param {Req} r
 * @param {Sinks} to
 * @param {(tag: number, outcome: number, code: string) => unknown} back
 * @param {boolean} stamped whether the request came from the run worker, whose replacement drops its answer: the editor
 *   core's own downloads are not stamped, since the core that asked lives on when the run worker is replaced
 */
function carryDownload(f, r, to, back, stamped) {
  const name = f.str(r.a, r.b);
  const bytes = blobAt(f, r.c, r.d);
  const current = stamped ? stampFrom(to) : () => true;
  /** @type {(tag: number, outcome: number, code: string) => void} */
  const sent = (tag, outcome, code) => { if (current()) back(tag, outcome, code); };
  if (!bytes) {
    // the core waits on the tag, so a request that names bytes that are not there is refused, not dropped
    sent(r.f, SAVE_OUTCOME.REFUSED, "malformed");
    return;
  }
  // an offer that throws is still an answer: the core waits on the tag
  void to.offer(name, bytes, MIME_TYPE.get(r.e) ?? "text/plain").then(
    (o) => {
      if (o.message) to.say(o.message);
      sent(r.f, o.outcome, o.code);
    },
    (err) => {
      const code = String((err && err.message) || err || "unavailable");
      to.say(`${name} was not saved (${code}).`);
      sent(r.f, SAVE_OUTCOME.REFUSED, code);
    },
  );
}

/**
 * A picture the run asked to be decoded or encoded, and its answer sent back to the run under its tag. The answer
 * carries the stamp every answer does: it is dropped when the worker that asked is no longer current (KH3so9, as e3B3nx).
 * @param {number} tag
 * @param {Uint8Array | null} bytes what the request names, null when the frame does not hold it
 * @param {(bytes: Uint8Array) => Promise<import("./pictures.js").PictureAnswer>} work
 * @param {Sinks} to
 */
function carryPicture(tag, bytes, work, to) {
  const current = stampFrom(to);
  const back = (/** @type {import("./pictures.js").PictureAnswer} */ a) => {
    if (current()) to.live("livepictured", [tag, a.outcome, a.width, a.height, a.data]);
  };
  const failed = (/** @type {string} */ why) => back({ outcome: PICTURE_OUTCOME.FAILED, width: 0, height: 0, data: new TextEncoder().encode(why) });
  // the core waits on the tag, so every way out is an answer — dropped only with the worker that asked, once it is gone
  if (!bytes) void failed("malformed");
  else void work(bytes).then(back, (err) => failed(String((err && err.message) || err)));
  return true;
}

/** Why a request the editor core did not take as remembered is not performed. */
const NOT_REMEMBERED = "not_remembered";

/**
 * A fetch for the page's performer, if it has one, and what happened sent back to the run worker that asked. The editor
 * core remembers it before anything sends it, and nothing is sent for a worker that went meanwhile: its recovery says it
 * was interrupted.
 * @param {number} tag
 * @param {Uint8Array} bytes what the editor core remembers
 * @param {string} call what the performer is given, as the core made it
 * @param {Sinks} to
 */
function carryFetch(tag, bytes, call, to) {
  const perform = to.perform;
  if (!perform) return;
  const current = stampFrom(to);
  const back = (/** @type {object | null} */ reply, /** @type {Uint8Array} */ body = new Uint8Array(0)) => {
    if (current()) to.live("livefetched", [tag, JSON.stringify(reply), body]);
  };
  const unkept = () => back({ why: NOT_REMEMBERED });
  void Promise.resolve(to.core("handed", [bytes])).then((took) => {
    if (/** @type {any} */ (took)?.code !== 0) return unkept();
    // a performer that breaks may have sent it: the answer says nothing the core takes for a fact
    if (current()) void perform(call).then((a) => back(a.reply, a.body), () => back(null));
  }, unkept);
}

/**
 * A question for a key, ahead of a fetch: the page says whether it holds one, never what it is. Always answered, as the
 * request waits on it.
 * @param {number} tag
 * @param {import("./secrets.js").KeyAsk} ask
 * @param {Sinks} to
 */
function carryKey(tag, ask, to) {
  const current = stampFrom(to);
  const back = (/** @type {boolean} */ held) => {
    if (current()) to.live("livekeyed", [tag, held ? 1 : 0]);
  };
  if (!to.key) return back(false);
  void to.key(ask).then(back, () => back(false));
}

/**
 * A Program's ask or tool call, and what was said of it sent back to the run worker that asked. The editor core remembers
 * it before anything makes it. A worker gone meanwhile has nothing made for it: its recovery says it was interrupted, so
 * the person's usage is not spent, and nothing is changed, for an answer nobody takes.
 * @param {number} tag
 * @param {Uint8Array} bytes what the editor core remembers
 * @param {string} call what the performer is given, as the core made it
 * @param {(call: string) => Promise<string>} make
 * @param {Sinks} to
 */
function carryCall(tag, bytes, call, make, to) {
  const current = stampFrom(to);
  const back = (/** @type {string} */ reply) => {
    if (current()) to.live("liveperformed", [tag, reply]);
  };
  // what the core did not take is not made, and is still owed an outcome, with the word the core reads
  const unkept = () => back(JSON.stringify({ error: { code: NOT_REMEMBERED } }));
  void Promise.resolve(to.core("handed", [bytes])).then((took) => {
    if (/** @type {any} */ (took)?.code !== 0) return unkept();
    if (current()) void make(call).then(back, () => back(""));
  }, unkept);
}

/**
 * A server's listing, asked ahead of a tool call. Asking twice is harmless, so it is not remembered, and it is always
 * answered: the call waits on it.
 * @param {number} tag
 * @param {string} server
 * @param {Sinks} to
 */
function carryList(tag, server, to) {
  const current = stampFrom(to);
  const back = (/** @type {string} */ reply) => {
    if (current()) to.live("livelisted", [tag, reply]);
  };
  if (!to.list) return void back(JSON.stringify({ missing: "mcp" }));
  void Promise.resolve(to.list(server)).then(back, () => back(""));
}

/**
 * A request handed over, to whoever the core says it is for. A page with no such performer asks and calls nothing.
 * @param {number} performer a `PERFORMER`
 * @param {number} tag
 * @param {Uint8Array} bytes
 * @param {string} call
 * @param {Sinks} to
 */
function carryPerform(performer, tag, bytes, call, to) {
  if (performer === PERFORMER.FETCH) return carryFetch(tag, bytes, call, to);
  const make = performer === PERFORMER.TOOL ? to.tool : to.ask;
  if (make) carryCall(tag, bytes, call, make, to);
}

/**
 * A request in a frame from the run worker's live views. True when it was carried out; false leaves it to the caller (the
 * frame's timer, the devices and the measuring need the page's own state).
 * @param {import("./abi.js").Frame} f
 * @param {Req} r
 * @param {Sinks} to
 * @returns {boolean}
 */
export function relayFromRun(f, r, to) {
  switch (r.kind) {
    case REQUEST.MARK: void to.core("mark", [f.str(r.a, r.b), r.c, r.d, r.e]); return true;
    case REQUEST.STEP: void to.core("atstep", [r.a, r.b]); return true;
    case REQUEST.LOG: return carry(f, r.a, r.b, (b) => void to.core("logtail", [b]));
    case REQUEST.SLOTS: return carry(f, r.a, r.b, (b) => void to.core("runslots", [b]));
    case REQUEST.REPORT:
      // the answer to a job that waited for a recovery's replay: shown as any report is, and a run it painted gets its views
      return carry(f, r.a, r.b, (b) => void Promise.resolve(to.core("report", [b])).then((shown) => {
        if (shown && /** @type {any} */ (shown).frame) {
          void to.live("liveshow", [0]);
          to.reopened();
        }
      }));
    // a book link the run worker could not do: the editor core's Book pane says why
    case REQUEST.BOOK_REFUSED: void to.core("bookrefused", [f.str(r.a, r.b)]); return true;
    case REQUEST.SAY: to.say(f.str(r.a, r.b)); return true;
    case REQUEST.OPEN: void to.core("openfile", [f.str(r.a, r.b), f.str(r.c, r.d), r.e]); return true;
    case REQUEST.KEYS: return carry(f, r.a, r.b, (b) => to.keys(INSTANCE.RUN, b));
    case REQUEST.GPU_PROGRAM: return carry(f, r.c, r.d, (b) => to.gpu.program(r.e, f.str(r.a, r.b), b));
    case REQUEST.GPU_DRAW: return carry(f, r.e, r.f, (b) => to.gpu.draw(r.a, r.b, r.c, r.d, b));
    case REQUEST.GPU_READ: to.gpu.read(r.a, r.b); return true;
    case REQUEST.AUDIO_FORMAT: to.audio.format(r.a, r.b, r.c); return true;
    // f32 samples, little-endian as every browser's platform is; a range that is not whole samples is dropped
    case REQUEST.AUDIO_BLOCKS: return carry(f, r.c, r.d, (b) => {
      if (b.byteLength % 4 === 0) to.audio.blocks(r.a, r.b, new Float32Array(b.buffer, b.byteOffset, b.byteLength >> 2));
    });
    // a store that could not be read is an answer too: the run goes on and keeps nothing
    case REQUEST.KEPT_LOAD: void to.kept.load().then((found) => to.live("livekept", [found.status, found.bytes])); return true;
    // `e` is nonzero when a request waits on this write: the run hears whether it was stored
    case REQUEST.KEPT_SAVE: return carry(f, r.c, r.d, (b) => {
      const program = f.str(r.a, r.b);
      if (!r.e) return void to.kept.save(program, b);
      const current = stampFrom(to);
      void Promise.resolve(to.kept.save(program, b, true)).then((why) => { if (current()) to.live("livekeptsaved", [r.e, why]); });
    });
    case REQUEST.KEPT_REFUSED: to.say(f.str(r.a, r.b)); return true;
    case REQUEST.DOWNLOAD: carryDownload(f, r, to, (tag, outcome, code) => to.live("livesaved", [tag, outcome, code]), true); return true;
    // a request handed over: the editor core remembers it before it is performed, so a run worker lost from here on
    // does not send it twice. `handed` says yes with 0.
    case REQUEST.PERFORM: return carry(f, r.a, r.b, (b) => carryPerform(r.e, r.f, b, f.str(r.c, r.d), to));
    case REQUEST.LIST_TOOLS: carryList(r.f, f.str(r.a, r.b), to); return true;
    case REQUEST.ASK_KEY: {
      const [origin, secret] = f.str(r.c, r.d).split(" ");
      carryKey(r.f, { file: f.str(r.a, r.b), origin, secret }, to);
      return true;
    }
    case REQUEST.DECODE: return carryPicture(r.f, blobAt(f, r.a, r.b), (b) => to.pictures.decode(b, r.c), to);
    case REQUEST.ENCODE: return carryPicture(r.f, blobAt(f, r.a, r.b), (b) => to.pictures.encode(b, r.c, r.d, r.e & 0xff, r.e >>> 8), to);
    default: return false;
  }
}

/**
 * A request in a frame from the editor core. True when it was carried out; false leaves it to the caller.
 * @param {import("./abi.js").Frame} f
 * @param {Req} r
 * @param {Sinks} to
 * @returns {boolean}
 */
export function relayFromCore(f, r, to) {
  switch (r.kind) {
    case REQUEST.STORAGE_GET: {
      const found = to.storage.get(f.str(r.a, r.b));
      void to.core("stored", [r.f, found.status, found.bytes]);
      return true;
    }
    case REQUEST.STORAGE_SET: return carry(f, r.c, r.d, (b) => void to.storage.set(f.str(r.a, r.b), b));
    case REQUEST.KEYS: return carry(f, r.a, r.b, (b) => to.keys(INSTANCE.CORE, b));
    case REQUEST.DOWNLOAD: carryDownload(f, r, to, (tag, outcome, code) => to.core("saved", [tag, outcome, code]), false); return true;
    case REQUEST.SAMPLE: to.agent.ask(r.e, f.str(r.a, r.b), f.str(r.c, r.d)); return true;
    case REQUEST.SAMPLE_ABORT: to.agent.abort(r.a); return true;
    // a book link the editor core resolved: the run worker plays it (a control, an action, its clock)
    case REQUEST.BOOK: void to.live("livebook", [f.str(r.a, r.b)]); return true;
    // a person opened a file, here or through the run worker's Open: what was typed for its name before is not its
    case REQUEST.FORGET_KEYS: to.forgetKeys?.(f.str(r.a, r.b)); return true;
    case REQUEST.CONSOLE: to.console(r.c, f.str(r.a, r.b)); return true;
    default: return false;
  }
}
