// The run worker's boot call answered with a trap settles `ready` false at once: the worker will never come
// up, so waiting the start's give-up timer (4 s) before a job is answered `unavailable` says nothing the
// trap does not. The trap used to be dropped like any other message with no id match (leaf ykJ6F5).
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRunner } from "../runner.js";

test("a run worker whose boot traps answers not-ready at once, not after the give-up timer", async () => {
  const realWorker = globalThis.Worker;
  globalThis.URL.createObjectURL = () => "blob:fake";
  globalThis.Worker = class {
    constructor() { this.dead = false; }
    postMessage(m) {
      if (m.op === "boot") {
        queueMicrotask(() => {
          if (!this.dead && this.onmessage) this.onmessage({ data: { id: m.id, trap: "invalid magic word", kind: "CompileError", panic: "" } });
        });
      }
    }
    terminate() { this.dead = true; }
  };
  try {
    const runner = createRunner(() => "", new ArrayBuffer(8), {});
    runner.spawn();
    const t0 = performance.now();
    const ok = await runner.ready();
    const ms = performance.now() - t0;
    assert.equal(ok, false);
    assert.ok(ms < 1000, `ready answered after ${Math.round(ms)} ms: the boot trap was dropped and the give-up timer said it`);
    runner.stop();
  } finally {
    globalThis.Worker = realWorker;
  }
});
