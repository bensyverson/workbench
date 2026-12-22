// A run worker lost again and again is not recovered for ever (bench/HOST.md `[host.outcome]`): past the page's cap
// the editor core is told (`rungaveup`) instead of being asked for another recovery, and the person is told too.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readWasm, instantiateCore } from "./wasm.mjs";
import { El, installDocument } from "./fake-dom.mjs";
import { makeCore } from "../host.js";
import { WATCHDOG_MS } from "../runner.js";

const until = async (what, f, ms = 8000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("the page gives up on a run it lost past its cap, and says so to the editor core", async () => {
  // the watchdog's ten seconds pass at once
  const real = globalThis.setTimeout;
  globalThis.setTimeout = (fn, ms, ...args) => real(fn, ms === WATCHDOG_MS ? 20 : ms, ...args);
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = readWasm().toString("base64");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "a.bench", text: "bench 1\nfn one() -> int { return 1 }\n" }]);
  const { body } = installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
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
      if (m.op === "runjob") return; // it hangs
      const r = this.core.run(m.op, m.args);
      this.reply({ id: m.id, buf: r.buf, t: r.t, result: r.result });
    }
    terminate() { this.dead = true; }
  };
  await import("../boot.js");
  const core = await until("the page to give up", () => workers.find((ops) => ops.includes("rungaveup")));
  const count = (op) => core.filter((o) => o === op).length;
  assert.equal(count("rungaveup"), 1);
  assert.equal(count("runlost"), 3, "the losses it recovered");
  assert.ok(core.lastIndexOf("runlost") < core.indexOf("rungaveup"));
  assert.ok(body.textContent.includes("was not recovered"), body.textContent);
});
