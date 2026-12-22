// The whole page, in a fake artifact with a fake `sample`: a Program's ask reaches it with the call the core made, and
// its answer reaches the Program (bench/HOST.md `[host.ask]`). The run worker is a second instance of the real core.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readWasm, instantiateCore } from "./wasm.mjs";
import { El, installDocument } from "./fake-dom.mjs";
import { makeCore } from "../host.js";

const PROGRAM = `bench 1
use host { Model, Tier, Ask, Answered, Message, Started }
use view { Node, View, el, text }

let ai: Model = Model(tier: .fast)

record State { said: String = "waiting" }
pub builder Help { x: int = 0 }
pub language Help {
  fn init(p: Help) -> State { return State() }
  fn step(st: inout State, p: Help, s: [Started max 1], asks: inout [Ask max 2], got: [Answered max 4]) {
    for x in s {
      asks.push(Ask(to: ai, system: "Be brief.", messages: [.(from: .user, text: "hello there")]))
    }
    for a in got {
      match a {
        .done(request, answer) => st.said = "it said " + answer.text
        .refused(request, why) => st.said = "refused {why}"
        .failed(request, why) => st.said = "failed " + why
      }
    }
  }
}
pub let help = Help()

pub ui Help {
  /// Board
  fn board(st: State, p: Help, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
`;

const until = async (what, f, ms = 8000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("an ask in an artifact reaches sample and its answer reaches the Program", async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = readWasm().toString("base64");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "help.bench", text: PROGRAM }]);
  const { body } = installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  globalThis.location = { search: "" };
  globalThis.window = globalThis;
  globalThis.URL.createObjectURL = () => "blob:x";
  const calls = [];
  const sample = async (...args) => { calls.push(args); return { text: "<b>yo</b>", truncated: false }; };
  globalThis.claude = { use: async (name) => (name === "sample" ? sample : null) };
  /** Each worker's ops, in the order they reached it, across workers. */
  const ops = [];
  globalThis.Worker = class {
    constructor() { this.core = null; }
    reply(data) { queueMicrotask(() => this.onmessage({ data })); }
    postMessage(m) {
      if (m.op === "boot") {
        void instantiateCore().then(({ instance }) => { this.core = makeCore(instance.exports); if (m.host) this.core.run("livehost", [m.host.place, m.host.deny]); this.reply({ id: m.id, ready: true }); });
        return;
      }
      ops.push(m.op);
      const r = this.core.run(m.op, m.args);
      this.reply({ id: m.id, buf: r.buf, t: r.t, result: r.result });
    }
    terminate() {}
  };
  await import("../boot.js");
  await until("the answer on the page", () => body.textContent.includes("it said <b>yo</b>") || root.textContent.includes("it said <b>yo</b>"));
  assert.equal(calls.length, 1);
  const [input, options] = calls[0];
  assert.deepEqual(input, [{ content: "Be brief.", role: "user" }, { content: "hello there", role: "user" }]);
  assert.deepEqual(options, { cache: { gcTime: 3600000, refresh: true }, modelTier: "quick" });
  assert.ok(ops.indexOf("handed") >= 0 && ops.indexOf("handed") < ops.indexOf("liveperformed"), ops.join(" "));
});
