// A job made for a run worker since thrown away, all the way through the page (bench/HOST.md `[host.outcome]`): the
// runner drops it unposted, the page tells the editor core (`rundropped`), and the job made again reaches the fresh
// worker, whose report the core takes.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readWasm, instantiateCore } from "./wasm.mjs";
import { El, installDocument } from "./fake-dom.mjs";
import { makeCore } from "../host.js";
import { REQUEST, readFrame } from "../abi.js";
import { requestsOf } from "../dom.js";

const until = async (what, f, ms = 8000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("the page drops a job made for a worker since gone, and runs the one made again", async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = readWasm().toString("base64");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "a.bench", text: "bench 1\nfn one() -> int { return 1 }\n" }]);
  installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  globalThis.location = { search: "" };
  globalThis.window = globalThis;
  globalThis.URL.createObjectURL = () => "blob:x";
  /** The workers started, each with the ops posted to it; `run` marks a run worker. @type {any[]} */
  const workers = [];
  let tripped = false;
  globalThis.Worker = class {
    constructor() {
      this.dead = false;
      this.ops = [];
      this.run = false;
      this.up = false;
      this.core = null;
      workers.push(this);
    }
    reply(data) { queueMicrotask(() => { if (!this.dead) this.onmessage({ data }); }); }
    postMessage(m) {
      if (m.op === "boot") {
        this.run = m.host !== undefined;
        void instantiateCore().then(({ instance }) => { this.core = makeCore(instance.exports); this.reply({ id: m.id, ready: true }); this.up = true; });
        return;
      }
      this.ops.push(m.op);
      const r = this.core.run(m.op, m.args);
      const answer = () => this.reply({ id: m.id, buf: r.buf, t: r.t, result: r.result });
      const asksForARun = !this.run && !tripped && r.buf instanceof ArrayBuffer && requestsOf(readFrame(r.buf)).some((q) => q.kind === REQUEST.RUN);
      if (!asksForARun) return answer();
      // the run worker dies between the core making the job and the page getting it
      tripped = true;
      void until("the run worker", () => workers.find((w) => w.run && w.up)).then(() => setTimeout(() => {
        workers.find((w) => w.run).onerror();
        answer();
      }, 0));
    }
    terminate() { this.dead = true; }
  };
  await import("../boot.js");
  const runs = () => workers.filter((w) => w.run);
  const core = await until("the editor core", () => workers.find((w) => !w.run && w.ops.includes("report")));
  assert.equal(core.ops.filter((o) => o === "rundropped").length, 1);
  assert.ok(core.ops.indexOf("runreplaced") < core.ops.indexOf("rundropped"), "the core hears of the loss first");
  assert.ok(core.ops.indexOf("rundropped") < core.ops.indexOf("report"));
  const jobs = runs().map((w) => w.ops.filter((o) => o === "runjob").length);
  assert.deepEqual(jobs, [0, 1], "only the job made again is posted, to the fresh worker");
});
