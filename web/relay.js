// Carries what one instance said to where it goes. The page reads none of it: a mark, a log tail or a slots message is
// bytes it hands to the other instance; storage, key tables, downloads and GPU requests are browser facts it carries out.
// Every branch here is about where a request goes, never about what it means.
import { MIME, REQUEST, SAVE_OUTCOME } from "./abi.js";
import { INSTANCE } from "./dom.js";

/**
 * Where requests go. `core` and `live` call an op on the editor core and on the run worker's instance.
 * @typedef {object} Sinks
 * @property {(op: string, args: any[]) => unknown} core
 * @property {(op: string, args: any[]) => unknown} live
 * @property {(instance: number, bytes: Uint8Array) => void} keys keeps an instance's key table
 * @property {{ get: (key: string) => { status: number, bytes: Uint8Array }, set: (key: string, bytes: Uint8Array) => boolean }} storage
 * @property {(name: string, bytes: Uint8Array, type: string) => Promise<{ outcome: number, code: string, message: string }>} offer
 * @property {(text: string) => void} say a short message over the page
 * @property {{ program: (id: number, glsl: string, table: Uint8Array) => void, draw: (id: number, node: number, w: number, h: number, words: Uint8Array) => void, read: (node: number, tag: number) => void }} gpu
 */

/** @typedef {{ kind: number, a: number, b: number, c: number, d: number, e: number, f: number }} Req */

/**
 * A download the core asked for, and its outcome sent back to the instance that asked.
 * @param {import("./abi.js").Frame} f
 * @param {Req} r
 * @param {Sinks} to
 * @param {(tag: number, outcome: number, code: string) => unknown} back
 */
function carryDownload(f, r, to, back) {
  const name = f.str(r.a, r.b);
  // an offer that throws is still an answer: the core waits on the tag
  void to.offer(name, f.blob.slice(r.c, r.c + r.d), r.e === MIME.HTML ? "text/html" : "text/plain").then(
    (o) => {
      if (o.message) to.say(o.message);
      back(r.f, o.outcome, o.code);
    },
    (err) => {
      const code = String((err && err.message) || err || "unavailable");
      to.say(`${name} was not saved (${code}).`);
      back(r.f, SAVE_OUTCOME.REFUSED, code);
    },
  );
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
    case REQUEST.LOG: void to.core("logtail", [f.blob.slice(r.a, r.a + r.b)]); return true;
    case REQUEST.SLOTS: void to.core("runslots", [f.blob.slice(r.a, r.a + r.b)]); return true;
    case REQUEST.OPEN: void to.core("openfile", [f.str(r.a, r.b), f.str(r.c, r.d)]); return true;
    case REQUEST.KEYS: to.keys(INSTANCE.RUN, f.blob.slice(r.a, r.a + r.b)); return true;
    case REQUEST.GPU_PROGRAM: to.gpu.program(r.e, f.str(r.a, r.b), f.blob.slice(r.c, r.c + r.d)); return true;
    case REQUEST.GPU_DRAW: to.gpu.draw(r.a, r.b, r.c, r.d, f.blob.slice(r.e, r.e + r.f)); return true;
    case REQUEST.GPU_READ: to.gpu.read(r.a, r.b); return true;
    case REQUEST.DOWNLOAD: carryDownload(f, r, to, (tag, outcome, code) => to.live("livesaved", [tag, outcome, code])); return true;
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
    case REQUEST.STORAGE_SET: to.storage.set(f.str(r.a, r.b), f.blob.slice(r.c, r.c + r.d)); return true;
    case REQUEST.KEYS: to.keys(INSTANCE.CORE, f.blob.slice(r.a, r.a + r.b)); return true;
    case REQUEST.DOWNLOAD: carryDownload(f, r, to, (tag, outcome, code) => to.core("saved", [tag, outcome, code])); return true;
    default: return false;
  }
}
