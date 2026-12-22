// A run worker thrown away for a trap is one the editor core hears of (bench/HOST.md `[host.outcome]`): what it keeps
// for the next one (the run's log, what was handed to a performer) is used only then.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readWasm, instantiateCore } from "./wasm.mjs";
import { El, installDocument } from "./fake-dom.mjs";
import { makeCore } from "../host.js";

const until = async (what, f, ms = 4000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("the page tells the editor core of a run worker that trapped", async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = readWasm().toString("base64");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "a.bench", text: "bench 1\nfn one() -> int { return 1 }\n" }]);
  installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  globalThis.location = { search: "" };
  globalThis.window = globalThis;
  globalThis.URL.createObjectURL = () => "blob:x";
  /** Each worker's ops, in the order posted. @type {string[][]} */
  const workers = [];
  globalThis.Worker = class {
    constructor() {
      this.dead = false;
      this.ops = [];
      this.core = null;
      workers.push(this.ops);
    }
    reply(data) { queueMicrotask(() => { if (!this.dead) this.onmessage({ data }); }); }
    postMessage(m) {
      if (m.op === "boot") {
        void instantiateCore().then(({ instance }) => { this.core = makeCore(instance.exports); this.reply({ id: m.id, ready: true }); });
        return;
      }
      this.ops.push(m.op);
      if (m.op === "runjob") return this.reply({ id: m.id, trap: "unreachable", panic: "boom" });
      const r = this.core.run(m.op, m.args);
      this.reply({ id: m.id, buf: r.buf, t: r.t, result: r.result });
    }
    terminate() { this.dead = true; }
  };
  await import("../boot.js");
  const core = await until("the run that trapped, told to the core", () => workers.find((ops) => ops.includes("runreplaced")));
  assert.ok(core.includes("init"), "the editor core's worker");
  assert.ok(!core.includes("runfailed") || core.indexOf("runreplaced") < core.indexOf("runfailed"));
});
