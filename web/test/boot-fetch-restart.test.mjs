// The whole plain page when its editor core panics and is restarted: every key typed is forgotten and asked for again
// (bench/HOST.md `[host.page-fetch]`). The restarted core is given the text shown under the first file's name, which may
// be another file's (a Preset's), so a key kept by name could go out for a file it was not typed for.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readWasm, instantiateCore } from "./wasm.mjs";
import { El, installDocument } from "./fake-dom.mjs";
import { makeCore } from "../host.js";

const KEY = "k3y-V4LUE-0123456789";

const PROGRAM = `bench 1
use host { Endpoint, Secret, Fetch, Fetched, Started, get }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "https://a.example", auth: .bearer(key: Secret(name: "a_key")))

record State { said: String = "waiting" }
pub builder Rates { x: int = 0 }
pub language Rates {
  fn init(p: Rates) -> State { return State() }
  fn step(st: inout State, p: Rates, s: [Started max 1], asks: inout [Fetch max 2], got: [Fetched max 4]) {
    for x in s {
      asks.push(api.get("/rate", "rate"))
    }
    for a in got {
      match a {
        .done(request, response) => st.said = "answered {response.status}"
        .refused(request, why) => st.said = "refused {why}"
        .failed(request, why) => st.said = "failed " + why
      }
    }
  }
}
pub let rates = Rates()

pub ui Rates {
  /// Board
  fn board(st: State, p: Rates, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
`;

const until = async (what, f, ms = 8000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("a restarted editor core forgets the keys typed: the next read asks again", async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = readWasm().toString("base64");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "rates.bench", text: PROGRAM }]);
  const { body } = installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  globalThis.location = { search: "?trace" };
  // the card's button says where it was pressed
  El.prototype.getBoundingClientRect = () => ({ left: 0, top: 0, width: 0, height: 0 });
  globalThis.window = globalThis;
  globalThis.URL.createObjectURL = () => "blob:x";
  const sent = [];
  globalThis.fetch = /** @type {any} */ (async (/** @type {Request} */ request) => {
    sent.push([request.method, request.url, request.headers.get("authorization"), request.credentials]);
    return new Response("1.1", { status: 200, headers: { "content-type": "text/plain" } });
  });
  /** Everything posted to either worker. */
  const posted = [];
  globalThis.Worker = class {
    constructor() { this.core = null; }
    reply(data) { queueMicrotask(() => this.onmessage({ data })); }
    postMessage(m) {
      if (m.op === "boot") {
        void instantiateCore().then(({ instance }) => { this.core = makeCore(instance.exports); if (m.host) this.core.run("livehost", [m.host.place, m.host.deny]); this.reply({ id: m.id, ready: true }); });
        return;
      }
      posted.push([m.op, m.args]);
      let r;
      try {
        r = this.core.run(m.op, m.args);
      } catch (err) {
        return this.reply({ id: m.id, trap: String(err), kind: "RuntimeError", panic: this.core.panicMessage() });
      }
      this.reply({ id: m.id, buf: r.buf, t: r.t, result: r.result });
    }
    terminate() {}
  };
  // `?trace` starts a readout on a repeating timer: it is not to hold the process open
  const every = globalThis.setInterval;
  globalThis.setInterval = /** @type {any} */ ((/** @type {() => void} */ f, /** @type {number} */ ms) => every(f, ms).unref());
  await import("../boot.js");
  const dialog = await until("the dialog", () => body.find("dialog")[0]);
  assert.equal(sent.length, 0, "nothing is sent before the key");
  const field = dialog.find("input")[0];
  field.value = KEY;
  const real = performance.now.bind(performance);
  performance.now = () => real() + 1000;
  dialog.find("button").find((b) => b.textContent === "Use this key").click();
  await until("the answer on the page", () => (body.textContent + root.textContent).includes("answered 200"));
  assert.equal(body.find("dialog").length, 0);
  await globalThis.wbCrash();
  await until("the restarted core", () => /was restarted/.test(root.textContent));
  // the run of a restarted core waits for the person, or asks at once; either way the key is asked for again
  const again = await until("the dialog again", () => {
    const card = root.find("button").find((b) => b.textContent === "Run anyway");
    // pressed as a person would, well after it was painted: the core judges a press by its time
    for (const f of card?.listeners.click ?? []) f({ type: "click", target: card, timeStamp: performance.now() });
    return body.find("dialog")[0] ?? (sent.length > 1 ? { textContent: "sent with no question" } : null);
  });
  assert.match(again.textContent, /a_key/);
  assert.equal(sent.length, 1, "nothing is sent with the key typed before");
  body.find("pre").forEach((p) => p.remove());
  performance.now = real;
});
