// The whole plain page, with a fake `fetch`: a Program's read of an endpoint with a key asks for it, is sent with it and
// gets its answer, and the value typed reaches no call on either instance (bench/HOST.md `[host.page-fetch]`). The run
// worker is a second instance of the real core.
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

test("a page asks for the key, sends the read with it and shows the answer", async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = readWasm().toString("base64");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "rates.bench", text: PROGRAM }]);
  const { body } = installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  globalThis.location = { search: "" };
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
      const r = this.core.run(m.op, m.args);
      this.reply({ id: m.id, buf: r.buf, t: r.t, result: r.result });
    }
    terminate() {}
  };
  await import("../boot.js");
  const dialog = await until("the dialog", () => body.find("dialog")[0]);
  assert.equal(sent.length, 0, "nothing is sent before the key");
  const field = dialog.find("input")[0];
  field.value = KEY;
  const real = performance.now.bind(performance);
  performance.now = () => real() + 1000;
  dialog.find("button").find((b) => b.textContent === "Use this key").click();
  await until("the answer on the page", () => (body.textContent + root.textContent).includes("answered 200"));
  performance.now = real;
  assert.deepEqual(sent, [["GET", "https://a.example/rate", `Bearer ${KEY}`, "omit"]]);
  const seen = posted.map(([op, args]) => `${op} ${args.map((a) => (a instanceof Uint8Array ? new TextDecoder().decode(a) : String(a))).join(" ")}`);
  assert.ok(seen.some((s) => s.startsWith("livekeyed ")) && seen.some((s) => s.startsWith("livefetched ")), seen.join("\n").slice(0, 2000));
  assert.ok(!seen.join("\n").includes(KEY), "no call holds the value");
});
