// web/relay.js carries what one instance said to the place it goes: the run worker's mark, step, log, slots and file to
// the editor core, its key table to the page's router, its GPU requests to web/gpu.js; the editor core's storage requests
// to the page's storage and its table to the router; and a download's outcome back to whichever instance asked. The page
// reads none of the bytes it forwards (a log, slots) and no word of what a mark means.
import { test } from "node:test";
import assert from "node:assert/strict";
import { PICTURE_FORMAT, PICTURE_OUTCOME, REQUEST, SAVE_OUTCOME, SEVERITY, STORE_STATUS } from "../abi.js";
import { INSTANCE } from "../dom.js";
import { relayFromCore, relayFromRun } from "../relay.js";

const enc = new TextEncoder();
const dec = new TextDecoder();

/** A frame with `strings` in its blob, back to back, and a request of `kind` whose arguments name them. */
function request(kind, args = {}) {
  const f = { blob: new Uint8Array(0), str: () => "" };
  const parts = [];
  let at = 0;
  const put = (v) => {
    const b = typeof v === "string" ? enc.encode(v) : v;
    parts.push(b);
    const at0 = at;
    at += b.length;
    return [at0, b.length];
  };
  const r = { kind, a: 0, b: 0, c: 0, d: 0, e: 0, f: 0 };
  for (const [slot, v] of Object.entries(args)) {
    if (typeof v === "number") r[slot] = v;
    else {
      const [off, len] = put(v);
      r[slot] = off;
      r[String.fromCharCode(slot.charCodeAt(0) + 1)] = len;
    }
  }
  const blob = new Uint8Array(at);
  let o = 0;
  for (const p of parts) { blob.set(p, o); o += p.length; }
  f.blob = blob;
  f.str = (off, len) => dec.decode(blob.subarray(off, off + len));
  return { f, r };
}

function sinks() {
  const log = [];
  const to = {
    log,
    core: (op, args) => { log.push(["core", op, ...args]); return Promise.resolve(); },
    live: (op, args) => { log.push(["live", op, ...args]); return Promise.resolve(); },
    keys: (instance, bytes) => log.push(["keys", instance, [...bytes]]),
    storage: {
      get: (key) => { log.push(["get", key]); return { status: STORE_STATUS.FOUND, bytes: Uint8Array.of(7, 8) }; },
      set: (key, bytes) => { log.push(["set", key, [...bytes]]); return true; },
    },
    offer: async (name, bytes, type) => { log.push(["offer", name, [...bytes], type]); return { outcome: SAVE_OUTCOME.REFUSED, code: "declined", message: `${name} was not saved` }; },
    say: (m) => log.push(["say", m]),
    console: (sev, line) => log.push(["console", sev, line]),
    reopened: () => log.push(["reopened"]),
    gpu: {
      program: (...a) => log.push(["gpu.program", ...a.map((x) => (x instanceof Uint8Array ? [...x] : x))]),
      draw: (...a) => log.push(["gpu.draw", ...a.map((x) => (x instanceof Uint8Array ? [...x] : x))]),
      read: (...a) => log.push(["gpu.read", ...a]),
    },
  };
  return to;
}

test("a run that keeps values asks for the page's store, is answered, and has what it keeps written", async () => {
  const to = sinks();
  to.kept = {
    load: async () => ({ status: STORE_STATUS.FOUND, bytes: enc.encode('{"day":{}}') }),
    save: (program, bytes) => to.log.push(["kept.save", program, dec.decode(bytes)]),
  };
  const load = request(REQUEST.KEPT_LOAD);
  assert.equal(relayFromRun(load.f, load.r, to), true);
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(to.log, [["live", "livekept", STORE_STATUS.FOUND, enc.encode('{"day":{}}')]]);
  to.log.length = 0;
  const save = request(REQUEST.KEPT_SAVE, { a: "day", c: enc.encode('{"n":1}') });
  assert.equal(relayFromRun(save.f, save.r, to), true);
  const no = request(REQUEST.KEPT_REFUSED, { a: "not kept" });
  assert.equal(relayFromRun(no.f, no.r, to), true);
  assert.deepEqual(to.log, [["kept.save", "day", '{"n":1}'], ["say", "not kept"]]);
});

test("a mark the run worker made goes to the editor core with the file, the range and the hash, read by nothing on the way", () => {
  const to = sinks();
  const { f, r } = request(REQUEST.MARK, { a: "dir/a.bench", c: 3, d: 9, e: 0xdead_beef });
  assert.equal(relayFromRun(f, r, to), true);
  assert.deepEqual(to.log, [["core", "mark", "dir/a.bench", 3, 9, 0xdead_beef]]);
});

test("the step, the log, the slots and the file the run worker names go to the editor core, the bytes unread", () => {
  const to = sinks();
  for (const [kind, args] of [
    [REQUEST.STEP, { a: 5, b: 2 }],
    [REQUEST.LOG, { a: Uint8Array.of(1, 2, 3, 4) }],
    [REQUEST.SLOTS, { a: Uint8Array.of(9, 9) }],
    [REQUEST.OPEN, { a: "pkg", c: "dir/b.bench", e: 2 }],
  ]) {
    const { f, r } = request(kind, args);
    assert.equal(relayFromRun(f, r, to), true);
  }
  assert.deepEqual(to.log, [
    ["core", "atstep", 5, 2],
    ["core", "logtail", Uint8Array.of(1, 2, 3, 4)],
    ["core", "runslots", Uint8Array.of(9, 9)],
    ["core", "openfile", "pkg", "dir/b.bench", 2],
  ]);
});

test("a report the run worker owes the editor core goes to its report call, and the views of a run it painted are asked for", async () => {
  const to = sinks();
  to.core = (op, args) => { to.log.push(["core", op, ...args]); return Promise.resolve({ frame: {} }); };
  const { f, r } = request(REQUEST.REPORT, { a: Uint8Array.of(4, 5, 6) });
  assert.equal(relayFromRun(f, r, to), true);
  await new Promise((res) => setTimeout(res, 0));
  assert.deepEqual(to.log, [["core", "report", Uint8Array.of(4, 5, 6)], ["live", "liveshow", 0], ["reopened"]]);
  // a report the core dropped as stale paints nothing, so no views are asked for
  const quiet = sinks();
  quiet.core = (op, args) => { quiet.log.push(["core", op, ...args]); return Promise.resolve({}); };
  assert.equal(relayFromRun(f, r, quiet), true);
  await new Promise((res) => setTimeout(res, 0));
  assert.deepEqual(quiet.log, [["core", "report", Uint8Array.of(4, 5, 6)]]);
});

test("a finding's line from the editor core goes to the console sink with its severity, the text unread", () => {
  const to = sinks();
  const { f, r } = request(REQUEST.CONSOLE, { a: "a.bench 1:1 E005 error: bad", c: SEVERITY.ERROR });
  assert.equal(relayFromCore(f, r, to), true);
  assert.deepEqual(to.log, [["console", SEVERITY.ERROR, "a.bench 1:1 E005 error: bad"]]);
});

test("a book link the editor core resolved goes to the run worker as the URL it wrote, unread", () => {
  const to = sinks();
  const { f, r } = request(REQUEST.BOOK, { a: "wb:control?name=a&press=go" });
  assert.equal(relayFromCore(f, r, to), true);
  assert.deepEqual(to.log, [["live", "livebook", "wb:control?name=a&press=go"]]);
});

test("a link the run worker could not do goes to the editor core as the reason it wrote, unread", () => {
  const to = sinks();
  const { f, r } = request(REQUEST.BOOK_REFUSED, { a: "the run has no action `a`" });
  assert.equal(relayFromRun(f, r, to), true);
  assert.deepEqual(to.log, [["core", "bookrefused", "the run has no action `a`"]]);
});

test("a key table is kept for the instance that sent it", () => {
  const to = sinks();
  const run = request(REQUEST.KEYS, { a: Uint8Array.of(1, 2) });
  assert.equal(relayFromRun(run.f, run.r, to), true);
  const core = request(REQUEST.KEYS, { a: Uint8Array.of(3) });
  assert.equal(relayFromCore(core.f, core.r, to), true);
  assert.deepEqual(to.log, [["keys", INSTANCE.RUN, [1, 2]], ["keys", INSTANCE.CORE, [3]]]);
});

test("the GPU requests of the run worker go to web/gpu.js: a program by its id, a draw, a read", () => {
  const to = sinks();
  const program = request(REQUEST.GPU_PROGRAM, { a: "void main() {}", c: Uint8Array.of(5, 6), e: 3 });
  const draw = request(REQUEST.GPU_DRAW, { a: 3, b: 1 << 24, c: 64, d: 32, e: Uint8Array.of(0, 0, 128, 63) });
  const read = request(REQUEST.GPU_READ, { a: 1 << 24, b: 11 });
  for (const { f, r } of [program, draw, read]) assert.equal(relayFromRun(f, r, to), true);
  assert.deepEqual(to.log, [
    ["gpu.program", 3, "void main() {}", [5, 6]],
    ["gpu.draw", 3, 1 << 24, 64, 32, [0, 0, 128, 63]],
    ["gpu.read", 1 << 24, 11],
  ]);
});

test("the editor core's storage requests go to the page's storage, and a read is answered with what it found", async () => {
  const to = sinks();
  const get = request(REQUEST.STORAGE_GET, { a: "layout", f: 12 });
  assert.equal(relayFromCore(get.f, get.r, to), true);
  const set = request(REQUEST.STORAGE_SET, { a: "layout", c: Uint8Array.of(1, 2, 3) });
  assert.equal(relayFromCore(set.f, set.r, to), true);
  assert.deepEqual(to.log, [
    ["get", "layout"],
    ["core", "stored", 12, STORE_STATUS.FOUND, Uint8Array.of(7, 8)],
    ["set", "layout", [1, 2, 3]],
  ]);
});

test("a download's outcome goes back to the instance that asked, by its tag", async () => {
  const to = sinks();
  const asked = request(REQUEST.DOWNLOAD, { a: "a.html", c: Uint8Array.of(60, 33), e: 0, f: 5 });
  assert.equal(relayFromCore(asked.f, asked.r, to), true);
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(to.log, [
    ["offer", "a.html", [60, 33], "text/html"],
    ["say", "a.html was not saved"],
    ["core", "saved", 5, SAVE_OUTCOME.REFUSED, "declined"],
  ]);
  const fromRun = sinks();
  const again = request(REQUEST.DOWNLOAD, { a: "b.txt", c: Uint8Array.of(1), e: 1, f: 6 });
  assert.equal(relayFromRun(again.f, again.r, fromRun), true);
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(fromRun.log.at(-1), ["live", "livesaved", 6, SAVE_OUTCOME.REFUSED, "declined"]);
  assert.equal(fromRun.log[0][3], "text/plain");
});

/** The sinks of a download test: a dialog the test holds open, and the page's current worker under the test's control. */
function downloadSinks() {
  const to = sinks();
  /** @type {((o: { outcome: number, code: string, message: string }) => void) | null} */
  let held = null;
  let current = "w1";
  to.worker = () => current;
  to.offer = (name) => { to.log.push(["offer", name]); return new Promise((res) => { held = res; }); };
  return { to, held: () => held, replace: (/** @type {string | null} */ w) => { current = w; } };
}

const downloadAsk = () => request(REQUEST.DOWNLOAD, { a: "a.html", c: Uint8Array.of(60, 33), e: 0, f: 5 });

test("a download's answer is dropped when the worker that asked was replaced, even twice over: the new one's tags restart, and an answer for the old one could answer its first request (e3B3nx)", async () => {
  const { to, held, replace } = downloadSinks();
  const asked = downloadAsk();
  assert.equal(relayFromRun(asked.f, asked.r, to), true, "the dialog opens");
  replace("w2");
  replace("w3");
  held()?.({ outcome: SAVE_OUTCOME.SAVED, code: "", message: "" });
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(to.log, [["offer", "a.html"]], "the answer reached no worker, not even the last one");
});

test("a download's answer with no replacement still goes back to the worker that asked (e3B3nx)", async () => {
  const { to, held } = downloadSinks();
  const asked = downloadAsk();
  assert.equal(relayFromRun(asked.f, asked.r, to), true, "the dialog opens");
  held()?.({ outcome: SAVE_OUTCOME.SAVED, code: "", message: "" });
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(to.log, [["offer", "a.html"], ["live", "livesaved", 5, SAVE_OUTCOME.SAVED, ""]]);
});

test("an answer stamped with a worker the page never had is dropped: the stamp is the worker at the ask, and nothing else answers (e3B3nx)", async () => {
  const { to, held, replace } = downloadSinks();
  replace(null); // no worker when the ask came in (the page's inline core, or none yet)
  const asked = downloadAsk();
  assert.equal(relayFromRun(asked.f, asked.r, to), true, "the dialog opens");
  replace("w1"); // a worker now: the one the ask was stamped with never existed as the page's
  held()?.({ outcome: SAVE_OUTCOME.SAVED, code: "", message: "" });
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(to.log, [["offer", "a.html"]], "the answer is for a worker that never existed");
});

/** The sinks of a picture test, as downloadSinks is of a download: a codec the test holds, and the page's current worker under the test's control. */
function pictureSinks() {
  const to = sinks();
  /** @type {((a: { outcome: number, width: number, height: number, data: Uint8Array }) => void) | null} */
  let held = null;
  let current = "w1";
  to.worker = () => current;
  to.pictures = {
    decode: (bytes) => { to.log.push(["decode", [...bytes]]); return new Promise((res) => { held = res; }); },
    encode: (rgba) => { to.log.push(["encode", [...rgba]]); return new Promise((res) => { held = res; }); },
  };
  return { to, held: () => held, replace: (/** @type {string | null} */ w) => { current = w; } };
}

const decodeAsk = () => request(REQUEST.DECODE, { a: Uint8Array.of(1, 2), c: 800, f: 11 });
const encodeAsk = () => request(REQUEST.ENCODE, { a: Uint8Array.of(1, 2, 3, 4), c: 1, d: 1, e: PICTURE_FORMAT.JPEG | (80 << 8), f: 12 });

test("a picture's answer is dropped when the worker that asked was replaced: the new one's picture tags restart, and an answer for the old one could answer its first request (KH3so9)", async () => {
  const { to, held, replace } = pictureSinks();
  const asked = decodeAsk();
  assert.equal(relayFromRun(asked.f, asked.r, to), true, "the codec runs");
  replace("w2");
  held()?.({ outcome: PICTURE_OUTCOME.DONE, width: 2, height: 1, data: Uint8Array.of(9) });
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(to.log, [["decode", [1, 2]]], "the answer reached no worker, not even the last one");
});

test("a picture's answer is dropped when the worker that asked was replaced twice over, an encode's like a decode's (KH3so9)", async () => {
  const { to, held, replace } = pictureSinks();
  const asked = encodeAsk();
  assert.equal(relayFromRun(asked.f, asked.r, to), true, "the codec runs");
  replace("w2");
  replace("w3");
  held()?.({ outcome: PICTURE_OUTCOME.DONE, width: 1, height: 1, data: Uint8Array.of(9) });
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(to.log, [["encode", [1, 2, 3, 4]]], "the answer reached no worker, not even the last one");
});

test("a picture's answer with no replacement still goes back to the worker that asked (KH3so9)", async () => {
  const { to, held } = pictureSinks();
  const asked = decodeAsk();
  assert.equal(relayFromRun(asked.f, asked.r, to), true, "the codec runs");
  held()?.({ outcome: PICTURE_OUTCOME.DONE, width: 2, height: 1, data: Uint8Array.of(9) });
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(to.log, [["decode", [1, 2]], ["live", "livepictured", 11, PICTURE_OUTCOME.DONE, 2, 1, Uint8Array.of(9)]]);
});

test("a decode that throws is still an answer: it goes back while the worker that asked is current, and is dropped once that worker is gone (KH3so9)", async () => {
  const kept = pictureSinks();
  kept.to.pictures.decode = async () => { throw new Error("boom"); };
  const asked = decodeAsk();
  assert.equal(relayFromRun(asked.f, asked.r, kept.to), true, "the codec runs");
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(kept.to.log, [["live", "livepictured", 11, PICTURE_OUTCOME.FAILED, 0, 0, enc.encode("boom")]], "the thrown decode is answered as a failure");
  const lost = pictureSinks();
  lost.to.pictures.decode = async () => { throw new Error("boom"); };
  const again = decodeAsk();
  assert.equal(relayFromRun(again.f, again.r, lost.to), true, "the codec runs");
  lost.replace("w2");
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(lost.to.log, [], "the failed answer is dropped with the worker that asked");
});

test("a request whose blob range lies outside the frame's blob is dropped, not carried short; a download of one is refused by its tag", async () => {
  const to = sinks();
  const forged = [
    request(REQUEST.LOG, { a: 0, b: 99 }),
    request(REQUEST.SLOTS, { a: 1000, b: 1 }),
    request(REQUEST.KEYS, { a: -1, b: 1 }),
    request(REQUEST.GPU_PROGRAM, { a: "x", c: 0, d: 50, e: 3 }),
    request(REQUEST.GPU_DRAW, { a: 3, b: 1 << 24, c: 8, d: 8, e: 4, f: 0xffffffff }),
  ];
  for (const { f, r } of forged) assert.equal(relayFromRun(f, r, to), true, "consumed: the caller has nothing to do with it");
  assert.deepEqual(to.log, [], "nothing reached the core, the router or the GPU");
  const run = request(REQUEST.DOWNLOAD, { a: "a.html", c: 0, d: 99, e: 0, f: 5 });
  assert.equal(relayFromRun(run.f, run.r, to), true);
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(to.log, [["live", "livesaved", 5, SAVE_OUTCOME.REFUSED, "malformed"]]);
  const core = sinks();
  const store = request(REQUEST.STORAGE_SET, { a: "k", c: 3, d: 9 });
  assert.equal(relayFromCore(store.f, store.r, core), true);
  assert.deepEqual(core.log, []);
});

test("a request that is not the relay's is left to the caller", () => {
  const to = sinks();
  for (const kind of [REQUEST.TIMER, REQUEST.MEASURE, REQUEST.DEVICES, REQUEST.RUN, REQUEST.MORE, REQUEST.FRAMES]) {
    const { f, r } = request(kind, { a: 1 });
    assert.equal(relayFromRun(f, r, to), false, `run ${kind}`);
    assert.equal(relayFromCore(f, r, to), false, `core ${kind}`);
  }
  assert.deepEqual(to.log, []);
  // and a request that only the other instance may make is not carried out
  const mark = request(REQUEST.MARK, { a: "a", c: 1, d: 2, e: 3 });
  assert.equal(relayFromCore(mark.f, mark.r, to), false, "the editor core does not forward a mark to itself");
  const store = request(REQUEST.STORAGE_GET, { a: "k", f: 1 });
  assert.equal(relayFromRun(store.f, store.r, to), false, "storage is the editor core's");
  assert.deepEqual(to.log, []);
});

test("a run's picture requests go to the codecs, and each answer goes back under its tag", async () => {
  const to = sinks();
  to.pictures = {
    decode: async (bytes, fit) => { to.log.push(["decode", [...bytes], fit]); return { outcome: PICTURE_OUTCOME.DONE, width: 2, height: 1, data: Uint8Array.of(9) }; },
    encode: async (rgba, width, height, format, quality) => { to.log.push(["encode", [...rgba], width, height, format, quality]); throw new Error("boom"); },
  };
  const f = /** @type {any} */ ({ blob: Uint8Array.of(1, 2, 3, 4) });
  assert.ok(relayFromRun(f, { kind: REQUEST.DECODE, a: 0, b: 2, c: 800, d: 0, e: 0, f: 11 }, to));
  assert.ok(relayFromRun(f, { kind: REQUEST.ENCODE, a: 0, b: 4, c: 1, d: 1, e: PICTURE_FORMAT.JPEG | (80 << 8), f: 12 }, to));
  // bytes that are not in the frame are answered, since the core waits on the tag
  assert.ok(relayFromRun(f, { kind: REQUEST.DECODE, a: 2, b: 9, c: 0, d: 0, e: 0, f: 13 }, to));
  await new Promise((r) => setImmediate(r));
  const answers = to.log.filter((l) => l[1] === "livepictured").map((l) => [l[2], l[3], l[4], l[5], new TextDecoder().decode(l[6])]);
  assert.deepEqual(to.log.filter((l) => l[0] === "decode" || l[0] === "encode"), [["decode", [1, 2], 800], ["encode", [1, 2, 3, 4], 1, 1, PICTURE_FORMAT.JPEG, 80]]);
  assert.deepEqual(answers.sort((a, b) => a[0] - b[0]), [
    [11, PICTURE_OUTCOME.DONE, 2, 1, "\t"],
    [12, PICTURE_OUTCOME.FAILED, 0, 0, "boom"],
    [13, PICTURE_OUTCOME.FAILED, 0, 0, "malformed"],
  ]);
});

test("a save the run waits on is answered to the run once it is stored, and not to a worker that replaced it", async () => {
  let worker = {};
  const answers = [];
  const to = {
    ...sinks(),
    worker: () => worker,
    live: (op, args) => answers.push([op, ...args]),
    kept: { load: async () => ({}), save: async (_p, _b, confirm) => (confirm ? "quota" : undefined) },
  };
  const save = () => request(REQUEST.KEPT_SAVE, { a: "day", c: enc.encode('{"n":1}'), e: 7 });
  const one = save();
  relayFromRun(one.f, one.r, to);
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(answers, [["livekeptsaved", 7, "quota"]]);
  const two = save();
  relayFromRun(two.f, two.r, to);
  worker = {};
  await new Promise((r) => setImmediate(r));
  assert.equal(answers.length, 1);
});
