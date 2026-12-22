// The page's own storage and download outcomes (web/host.js), guarded because an artifact may refuse them; the calls on
// the cores the page core's words need; and the loop that runs a call's leftover work in a later task, inside the worker.
import { test } from "node:test";
import assert from "node:assert/strict";
import { instantiateCore } from "./wasm.mjs";
import { installDocument } from "./fake-dom.mjs";
import { GPU_ANSWER, HEADER, REQUEST, SAVE_OUTCOME, STORE_STATUS, STRIDE, VERSION, encodeGpuAnswer } from "../abi.js";
import { createStorage, framesAskMore, makeCore, offer, probeDownloads } from "../host.js";

const enc = (s) => new TextEncoder().encode(s);

/** A `localStorage` over a map, with a way to make each access fail. */
function area({ failGet = false, failSet = false } = {}) {
  const items = new Map();
  const touched = { get: 0, set: 0 };
  return {
    items,
    touched,
    getItem(k) { touched.get++; if (failGet) throw new Error("denied"); return items.has(k) ? items.get(k) : null; },
    setItem(k, v) { touched.set++; if (failSet) throw new Error("quota"); items.set(k, v); },
  };
}

test("storage keeps bytes under a key, and says when there is nothing", () => {
  const s = createStorage({ localStorage: area() });
  assert.equal(s.get("k").status, STORE_STATUS.MISSING);
  const bytes = Uint8Array.of(0, 255, 128, 10, 13, 200);
  assert.equal(s.set("k", bytes), true);
  const back = s.get("k");
  assert.equal(back.status, STORE_STATUS.FOUND);
  assert.deepEqual([...back.bytes], [...bytes], "any bytes, not only text");
  assert.equal(s.set("k", new Uint8Array(0)), true);
  assert.equal(s.get("k").status, STORE_STATUS.FOUND);
  assert.equal(s.get("k").bytes.length, 0);
});

test("a value the page did not write is missing, not a refusal", () => {
  const a = area();
  a.items.set("k", "not base64 !!");
  const s = createStorage({ localStorage: a });
  assert.equal(s.get("k").status, STORE_STATUS.MISSING);
  assert.equal(s.set("j", Uint8Array.of(1)), true, "and storage still works");
});

test("a browser that refuses the access itself is refused for the visit, and the access is not tried again", () => {
  let reads = 0;
  const win = { get localStorage() { reads++; throw new Error("denied"); } };
  const s = createStorage(win);
  assert.equal(s.get("k").status, STORE_STATUS.REFUSED);
  assert.equal(reads, 1);
  assert.equal(s.get("k").status, STORE_STATUS.REFUSED);
  assert.equal(s.set("k", Uint8Array.of(1)), false);
  assert.equal(reads, 1, "one refusal lasts the visit");
});

test("no storage object at all is a refusal too", () => {
  const s = createStorage({});
  assert.equal(s.get("k").status, STORE_STATUS.REFUSED);
  assert.equal(createStorage({ localStorage: null }).set("k", Uint8Array.of(1)), false);
});

test("a read that throws is refused for the visit: later reads and writes do not touch the storage", () => {
  const a = area({ failGet: true });
  const s = createStorage({ localStorage: a });
  assert.equal(s.get("k").status, STORE_STATUS.REFUSED);
  assert.equal(s.get("k").status, STORE_STATUS.REFUSED);
  assert.equal(s.set("k", Uint8Array.of(1)), false);
  assert.deepEqual(a.touched, { get: 1, set: 0 });
});

test("a write that throws is refused for the visit: later writes and reads do not touch the storage", () => {
  const a = area({ failSet: true });
  const s = createStorage({ localStorage: a });
  assert.equal(s.get("k").status, STORE_STATUS.MISSING, "reading still worked before the refusal");
  assert.equal(s.set("k", Uint8Array.of(1)), false);
  assert.equal(s.set("k", Uint8Array.of(2)), false);
  assert.equal(s.get("k").status, STORE_STATUS.REFUSED, "after a refusal everything is refused");
  assert.deepEqual(a.touched, { get: 1, set: 1 });
});

test("a download says how it came out: the host's save, the plain link, or a refusal with its reason", async () => {
  installDocument();
  globalThis.URL.createObjectURL = () => "blob:x";
  delete globalThis.claude;
  const bytes = enc("<!doctype html>");
  assert.deepEqual(await offer("a.html", bytes, "text/html"), { outcome: SAVE_OUTCOME.DOWNLOADED, code: "", message: "" });
  let decline = false;
  globalThis.claude = { use: async () => ({ save: async () => { if (decline) throw { code: "declined" }; } }) };
  probeDownloads();
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(await offer("a.html", bytes, "text/html"), { outcome: SAVE_OUTCOME.SAVED, code: "", message: "" });
  decline = true;
  const refused = await offer("a.html", bytes, "text/html");
  assert.equal(refused.outcome, SAVE_OUTCOME.REFUSED);
  assert.equal(refused.code, "declined");
  assert.match(refused.message, /a\.html was not saved: the save was declined/);
  delete globalThis.claude;
});

test("each word the page core added has a call on a core, and the real core answers each with nothing yet", async () => {
  const core = makeCore((await instantiateCore()).instance.exports);
  const none = (op, ...args) => assert.equal(core.run(op, args).buf, 0, op);
  none("stored", 1, STORE_STATUS.FOUND, Uint8Array.of(1, 2));
  none("stored", 2, STORE_STATUS.MISSING, new Uint8Array(0));
  none("saved", 1, SAVE_OUTCOME.REFUSED, "declined");
  none("mark", "a.bench", 3, 9, 0xdead_beef);
  assert.notEqual(core.run("atstep", [5, 2]).buf, 0, "a move is followed even to a step the history lacks");
  none("logtail", Uint8Array.of(1, 2, 3, 4));
  assert.equal(core.run("runslots", [Uint8Array.of(1, 2, 3, 4)]).buf, -3, "bytes that are not slots are refused");
  none("openfile", "pkg", "dir/a.bench", 2);
  none("chromeevent", Uint8Array.of(1, 2, 3, 4));
  // filled by the session leaf (uE2G9V): a lost run worker is answered with a recovery job
  assert.ok(core.run("runlost", []).buf instanceof ArrayBuffer, "runlost");
  // a replaced worker's dialog is taken off the page by the frame this answers
  assert.ok(core.run("runreplaced", []).buf instanceof ArrayBuffer, "runreplaced");
  none("rungaveup");
  none("liveframe", 1234.5);
  none("livecontinue");
  none("livesaved", 1, SAVE_OUTCOME.SAVED, "");
  none("livepictured", 1, 1, 1, 1, new Uint8Array(4));
});

test("a GPU answer is taken by the run worker's core, and bytes that are not an answer are refused", async () => {
  const core = makeCore((await instantiateCore()).instance.exports);
  assert.equal(core.run("livegpu", [encodeGpuAnswer({ tag: 3, kind: GPU_ANSWER.COMPILE_FAILED, log: "0:1: bad" })]).buf, 0);
  const pixels = encodeGpuAnswer({ tag: 4, kind: GPU_ANSWER.PIXELS, width: 1, height: 1, data: Float32Array.of(0.5, 0.25, 0, 1) });
  assert.equal(core.run("livegpu", [pixels]).buf, 0);
  assert.equal(core.run("livegpu", [Uint8Array.of(1, 2, 3)]).buf, -3);
});

/** A frame that asks for `MORE` (or not), in the bytes of a real one: a header, one line start, and the requests. */
function frameWith(kinds) {
  const w = new Uint32Array(HEADER.WORDS + 1 + kinds.length * STRIDE.REQUEST);
  w[HEADER.VERSION] = VERSION;
  w[HEADER.N_REQUESTS] = kinds.length;
  kinds.forEach((k, i) => { w[HEADER.WORDS + 1 + i * STRIDE.REQUEST] = k; });
  return w.buffer;
}

test("a frame asks for more when any of its requests is MORE", () => {
  assert.equal(framesAskMore(frameWith([])), false);
  assert.equal(framesAskMore(frameWith([REQUEST.TIMER])), false);
  assert.equal(framesAskMore(frameWith([REQUEST.TIMER, REQUEST.MORE])), true);
  assert.equal(framesAskMore(frameWith([REQUEST.MORE, REQUEST.TIMER])), true);
});

/** Exports that stand in for a core whose live calls leave work: each `live_continue` answers the next frame. */
function leftover(frames) {
  const calls = { more: 0 };
  let current = frames[0];
  const memory = { get buffer() { return current; } };
  return {
    calls,
    x: {
      memory,
      frame_ptr: () => 0,
      live_show: () => current.byteLength,
      live_continue: () => {
        calls.more++;
        current = frames[calls.more];
        return current.byteLength;
      },
    },
  };
}

test("work a call left is done in later tasks, each slice's frame posted unasked, until a frame asks for no more", async () => {
  const { x, calls } = leftover([frameWith([REQUEST.MORE]), frameWith([REQUEST.MORE]), frameWith([REQUEST.MORE]), frameWith([])]);
  const core = makeCore(x);
  const first = core.run("liveshow", []);
  assert.equal(first.more, true, "the answer to the call itself says it left work");
  const posted = [];
  core.continueLater((m) => posted.push(m));
  assert.equal(posted.length, 0, "a later task, so a message that arrived meanwhile runs first");
  assert.equal(calls.more, 0);
  // each slice is its own later task: wait for them, not a fixed time, which a loaded machine overruns
  for (const end = Date.now() + 2000; calls.more < 3 && Date.now() < end; ) {
    await new Promise((r) => setTimeout(r, 5));
  }
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(calls.more, 3);
  assert.equal(posted.length, 3);
  assert.ok(posted.every((m) => m.more === true && m.buf instanceof ArrayBuffer));
  assert.equal(framesAskMore(posted.at(-1).buf), false);
});

test("a call that leaves no work says so, and an ordinary call never loops", () => {
  const { x } = leftover([frameWith([]), frameWith([])]);
  const core = makeCore(x);
  assert.equal(core.run("liveshow", []).more, false);
});

test("a slice that traps is posted as a trap, and the loop stops", async () => {
  const { x } = leftover([frameWith([REQUEST.MORE])]);
  x.live_continue = () => { throw new Error("unreachable"); };
  const core = makeCore(x);
  core.run("liveshow", []);
  const posted = [];
  core.continueLater((m) => posted.push(m));
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(posted.length, 1);
  assert.equal(posted[0].more, true);
  assert.match(posted[0].trap, /unreachable/);
});

test("the page tells the core the browser's clock and zone before a frame, an event, a book link, an audio pull, a save's answer for either instance and a job", () => {
  const told = [];
  const memory = { get buffer() { return new ArrayBuffer(64); } };
  const x = {
    memory,
    frame_ptr: () => 0,
    alloc: () => 0,
    dealloc: () => {},
    live_wall: (epochMs, offsetMinutes) => told.push([epochMs, offsetMinutes]),
    live_frame: () => 0,
    live_event: () => 0,
    live_event_seen: () => 0,
    live_book: () => 0,
    live_audio_pull: () => 0,
    saved: () => 0,
    run_job: () => -3,
  };
  const core = makeCore(x);
  const now = Date.now();
  const zone = -new Date().getTimezoneOffset();
  for (const [op, args] of [
    ["liveframe", [16]],
    ["liveevent", [Uint8Array.of(1)]],
    ["liveeventseen", [Uint8Array.of(1), Uint8Array.of(2)]],
    ["livebook", ["wb:seek?t=1"]],
    ["liveaudiopull", [2]],
    // a save's answer can come after a long dialog: the outcome step must read the clock now, not the last event's (qPFO1c)
    ["livesaved", [1, SAVE_OUTCOME.SAVED, ""]],
    // the editor core's save's answer tells it too: with no run worker the editor core ran the job itself, so this
    // word can be the run's answer, and the same dialog can have opened (KH3so9)
    ["saved", [1, SAVE_OUTCOME.SAVED, ""]],
    ["runjob", [Uint8Array.of(1)]],
  ]) {
    told.length = 0;
    core.run(op, args);
    assert.equal(told.length, 1, `${op} tells the clock once, before it runs`);
    const [epochMs, offsetMinutes] = told[0];
    assert.ok(epochMs >= now && epochMs < now + 5000, `${op}: the browser's Date.now()`);
    assert.equal(offsetMinutes, zone, `${op}: east of UTC is positive`);
  }
});

test("a core with no clock call is left alone: an older core knows no clock", () => {
  const memory = { get buffer() { return new ArrayBuffer(64); } };
  const core = makeCore({ memory, frame_ptr: () => 0, live_frame: () => 0 });
  assert.equal(core.run("liveframe", [16]).buf, 0);
});
