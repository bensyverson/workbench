// The editor core's own download is not stamped with the run worker (WXz2Fs, found in review of a0358d47): a
// replacement of the run worker during the host's save dialog must not drop the answer the core is waiting on.
import { test } from "node:test";
import assert from "node:assert/strict";
import { REQUEST, SAVE_OUTCOME } from "../abi.js";
import { relayFromCore } from "../relay.js";

const enc = new TextEncoder();
const dec = new TextDecoder();

// A frame with strings in its blob, back to back, and a request of a kind whose arguments name them
// (as relay.test.mjs builds them).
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

// The page's sinks with the two the stamp needs: the current run worker, and an offer the test holds open.
function stampSinks() {
  const log = [];
  /** @type {((o: { outcome: number, code: string, message: string }) => void) | null} */
  let held = null;
  let current = "w1";
  const to = {
    log,
    core: (op, args) => { log.push(["core", op, ...args]); return Promise.resolve(); },
    live: (op, args) => { log.push(["live", op, ...args]); return Promise.resolve(); },
    keys: () => {},
    storage: { get: () => ({ status: 0, bytes: new Uint8Array(0) }), set: () => true },
    offer: (name) => { log.push(["offer", name]); return new Promise((res) => { held = res; }); },
    say: (m) => log.push(["say", m]),
    console: () => {},
    reopened: () => {},
    gpu: { program: () => {}, draw: () => {}, read: () => {} },
    audio: { format: () => {}, blocks: () => {} },
    kept: { load: async () => ({ status: 0, bytes: new Uint8Array(0) }), save: () => {} },
    pictures: { decode: async () => ({ outcome: 0, width: 0, height: 0, data: new Uint8Array(0) }), encode: async () => ({ outcome: 0, width: 0, height: 0, data: new Uint8Array(0) }) },
    agent: { ask: () => {}, abort: () => {} },
    worker: () => current,
  };
  return { to, held: () => held, replace: (/** @type {string | null} */ w) => { current = w; } };
}

const downloadAsk = () => request(REQUEST.DOWNLOAD, { a: "a.html", c: Uint8Array.of(60, 33), e: 0, f: 5 });
const tick = () => new Promise((r) => setTimeout(r, 5));

test("an editor core's download answer reaches the core that asked when the run worker was replaced", async () => {
  const { to, held, replace } = stampSinks();
  const asked = downloadAsk();
  assert.equal(relayFromCore(asked.f, asked.r, to), true, "the dialog opens");
  // the run worker is replaced for a reason that is not a loss (a trap in a live call, an error, the watchdog);
  // the editor core that asked lives on and waits on the tag
  replace("w2");
  held()?.({ outcome: SAVE_OUTCOME.SAVED, code: "", message: "" });
  await tick();
  assert.deepEqual(to.log, [["offer", "a.html"], ["core", "saved", 5, SAVE_OUTCOME.SAVED, ""]], "the answer reaches the core that asked");
});

test("an editor core's download answer reaches it when the stamp was taken while no worker was current (the respawn gap)", async () => {
  const { to, held, replace } = stampSinks();
  replace(null); // the gap: no worker is current
  const asked = downloadAsk();
  assert.equal(relayFromCore(asked.f, asked.r, to), true, "the dialog opens");
  replace("w2"); // the fresh worker starts while the dialog is open
  held()?.({ outcome: SAVE_OUTCOME.SAVED, code: "", message: "" });
  await tick();
  assert.deepEqual(to.log, [["offer", "a.html"], ["core", "saved", 5, SAVE_OUTCOME.SAVED, ""]], "the answer reaches the core that asked");
});

test("falsifier: with no replacement, the editor core's download answer reaches it (the drop is the replacement, not the path)", async () => {
  const { to, held } = stampSinks();
  const asked = downloadAsk();
  assert.equal(relayFromCore(asked.f, asked.r, to), true, "the dialog opens");
  held()?.({ outcome: SAVE_OUTCOME.SAVED, code: "", message: "" });
  await tick();
  assert.deepEqual(to.log, [["offer", "a.html"], ["core", "saved", 5, SAVE_OUTCOME.SAVED, ""]]);
});
