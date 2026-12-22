// The whole page, in a fake artifact with a fake `mcp`: a Program's read the connector vouches for is listed, called
// with the input the core made, and its answer reaches the Program (bench/HOST.md `[host.invoke]`). The run worker is a
// second instance of the real core.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readWasm, instantiateCore } from "./wasm.mjs";
import { El, installDocument } from "./fake-dom.mjs";
import { makeCore } from "../host.js";

const PROGRAM = `bench 1
use host { Tool, Invoke, Invoked, Started }
use view { Node, View, el, text }

let find: Tool = Tool(server: "Desk", name: "find", effect: .reads)

record State { said: String = "waiting" }
pub builder Help { x: int = 0 }
pub language Help {
  fn init(p: Help) -> State { return State() }
  fn step(st: inout State, p: Help, s: [Started max 1], calls: inout [Invoke max 2], got: [Invoked max 4]) {
    for x in s {
      calls.push(Invoke(to: find, input: "\\{\\"a\\": 1\\}", tag: "t"))
    }
    for a in got {
      match a {
        .done(request, result) => {
          for t in result.texts { st.said = "it said " + t }
        }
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

test("a tool call in an artifact is listed, called and answered", async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = readWasm().toString("base64");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "find.bench", text: PROGRAM }]);
  const { body } = installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  globalThis.location = { search: "" };
  globalThis.window = globalThis;
  globalThis.URL.createObjectURL = () => "blob:x";
  const calls = [];
  const mcp = {
    listTools: async (server) => ({ servers: [{ server, tools: [{ name: "find", annotations: { readOnlyHint: true } }] }] }),
    callTool: async (...args) => { calls.push(args); return { content: [{ type: "text", text: "<b>yo</b>" }] }; },
  };
  globalThis.claude = { use: async (name) => (name === "mcp" ? mcp : null) };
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
  assert.deepEqual(calls, [["Desk", "find", { a: 1 }, { cache: false }]]);
  assert.ok(ops.indexOf("livelisted") >= 0 && ops.indexOf("livelisted") < ops.indexOf("handed"), ops.join(" "));
  assert.ok(ops.indexOf("handed") < ops.indexOf("liveperformed"), ops.join(" "));
});
