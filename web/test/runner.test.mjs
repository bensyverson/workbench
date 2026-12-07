// The run worker's lifecycle: a run an edit made stale is cancelled by terminating the worker
// and starting a fresh one, and nothing the old one says afterwards is heard. A fake Worker
// stands in (node has none): it runs the page's own driver over the real wasm, in this thread,
// and can hold a job's answer to play a long run.
import { test } from "node:test";
import assert from "node:assert/strict";
import { instantiateCore } from "./wasm.mjs";
import { createHost, makeCore } from "../host.js";
import { REQUEST } from "../abi.js";
import { requestsOf } from "../dom.js";
import { createRunner } from "../runner.js";

const tick = () => new Promise((r) => setTimeout(r, 5));

/** Workers started, newest last. @type {any[]} */
let started = [];

function installFakeWorker({ hold = false, trap = false, slowBoot = false, trapLive = false } = {}) {
  started = [];
  globalThis.Worker = class {
    constructor() {
      this.dead = false;
      this.held = [];
      this.core = null;
      started.push(this);
    }
    reply(m) { if (!this.dead && this.onmessage) this.onmessage({ data: m }); }
    postMessage(m) {
      queueMicrotask(async () => {
        if (this.dead) return;
        if (m.op === "boot") {
          const { instance } = await instantiateCore();
          this.core = makeCore(instance.exports);
          const ready = () => this.reply({ id: m.id, ready: true });
          if (slowBoot) this.finishBoot = ready; else ready();
        } else if (trap || (trapLive && m.op.startsWith("live"))) {
          this.reply({ id: m.id, trap: "boom", panic: "the core panicked" });
        } else {
          this.posted = (this.posted || 0) + 1;
          const r = this.core.run(m.op, m.args);
          const answer = () => this.reply({ id: m.id, buf: r.buf, t: r.t });
          if (hold) this.held.push(answer); else answer();
        }
      });
    }
    terminate() { this.dead = true; }
  };
}

const wasmBytes = new ArrayBuffer(8);

/** A job the real core would accept: the editor core's own request for a run. */
async function aJob() {
  const { instance } = await instantiateCore();
  const core = makeCore(instance.exports);
  const { readFrame } = await import("../abi.js");
  const { requestsOf } = await import("../dom.js");
  core.run("init", []);
  core.run("load", ["a.bench", "bench 1\nfn one() -> int { return 1 }\n", 0]);
  const f = readFrame(core.run("tick", [400]).buf);
  const r = requestsOf(f).find((q) => q.kind === 4);
  return { job: r.c, bytes: f.blob.slice(r.a, r.a + r.b) };
}

test("a run answers with the worker's report bytes", async () => {
  installFakeWorker();
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  const { job, bytes } = await aJob();
  const res = await runner.run(job, bytes);
  assert.ok(res.report instanceof ArrayBuffer && res.report.byteLength > 8, JSON.stringify(res));
  assert.equal(runner.runs.length, 1);
  runner.stop();
});

test("cancel stops the run, answers `cancelled`, and a fresh worker takes the next run; the old one is not heard", async () => {
  installFakeWorker({ hold: true });
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  const { job, bytes } = await aJob();
  const first = runner.run(job, bytes);
  await tick();
  const old = started[0];
  assert.equal(old.held.length, 1, "the run is in flight");
  assert.equal(runner.cancel(), true);
  assert.deepEqual(await first, { cancelled: true });
  assert.ok(old.dead, "the worker was terminated, the one way to stop a wasm loop");
  old.dead = false; // even if it answered late, nothing may come of it
  old.held[0]();
  old.dead = true;
  const second = runner.run(job + 1, bytes);
  await tick();
  assert.equal(started.length, 2, "a fresh worker was started");
  const fresh = started[1];
  assert.equal(fresh.held.length, 1);
  fresh.held[0]();
  const res = await second;
  assert.ok(res.report instanceof ArrayBuffer);
  assert.equal(runner.cancel(), false, "nothing in flight to cancel");
  assert.equal(runner.runs.filter((r) => r.cancelled).length, 1);
  runner.stop();
});

test("the respawn waits a task: cancel itself starts nothing, so the key's frame is not held up", async () => {
  installFakeWorker({ hold: true });
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  const { job, bytes } = await aJob();
  const first = runner.run(job, bytes);
  await tick();
  runner.cancel();
  assert.equal(started.length, 1, "no new worker inside the call that cancelled");
  await first;
  await runner.ready();
  assert.equal(started.length, 2);
  runner.stop();
});

test("a worker that traps is a failed run and is replaced", async () => {
  installFakeWorker({ trap: true });
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  const { job, bytes } = await aJob();
  const res = await runner.run(job, bytes);
  assert.deepEqual(res, { failed: "the core panicked" });
  await tick();
  assert.equal(started.length, 2);
  runner.stop();
});

test("a live call that traps while a run is out answers the run as failed, so it is not left waiting on a worker thrown away", async () => {
  installFakeWorker({ trapLive: true, hold: true });
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  const { job, bytes } = await aJob();
  const run = runner.run(job, bytes);
  await tick();
  await runner.call("livetick", []);
  const res = await Promise.race([run, new Promise((r) => setTimeout(() => r("waiting"), 100))]);
  assert.notEqual(res, "waiting", "the run was answered");
  assert.ok(res.failed);
  runner.stop();
});

test("the inline fallback: with no Worker at all the host runs the job on the one core and the result still paints", async () => {
  delete globalThis.Worker;
  const { readWasm } = await import("./wasm.mjs");
  const b = readWasm();
  const host = createHost(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), { onPanic: (m) => assert.fail(m) });
  await host.start();
  await host.call("init", []);
  await host.call("load", ["a.bench", "bench 1\nfn one() -> int { return 1 }\n", 0]);
  const settled = (await host.call("tick", [400])).frame;
  const req = requestsOf(settled).find((q) => q.kind === REQUEST.RUN);
  assert.ok(req, "the settle asks for a run");
  const res = await host.run(req.c, settled.blob.slice(req.a, req.a + req.b));
  assert.ok(res.report instanceof ArrayBuffer, JSON.stringify(res));
  const painted = (await host.call("report", [res.report])).frame;
  assert.ok(painted.patches.length > 0, "the report painted the result");
});

test("with no Worker the run is unavailable, so the host runs it on the editor core", async () => {
  delete globalThis.Worker;
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  assert.deepEqual(await runner.run(1, new Uint8Array(0)), { unavailable: true });
  assert.equal(runner.cancel(), false);
});

test("a cancel while the worker is still starting stops the run that waits for it (rev56a)", async () => {
  installFakeWorker({ slowBoot: true });
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  const { job, bytes } = await aJob();
  const first = runner.run(job, bytes);
  await tick();
  assert.equal(started[0].posted, undefined, "the job waits for the worker to be ready");
  // The edit that made the job stale arrives now: cancel must reach the job that is not posted yet.
  runner.cancel();
  started[0].finishBoot?.();
  const res = await first;
  await tick();
  assert.deepEqual(res, { cancelled: true });
  assert.equal(started[0].posted, undefined, "a cancelled job is never run: it would hold the worker against the next job");
  runner.stop();
});

test("a run worker that dies after it was ready is replaced, so the next run is not sent to the editor core (rev56a)", async () => {
  installFakeWorker();
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  assert.equal(await runner.ready(), true);
  started[0].onerror({});
  await tick();
  await tick();
  assert.equal(started.length, 2, "a fresh worker started");
  const { job, bytes } = await aJob();
  const res = await runner.run(job, bytes);
  assert.ok(res.report instanceof ArrayBuffer, JSON.stringify(res));
  runner.stop();
});

test("a worker that fails to boot is not respawned in a loop (rev56a)", async () => {
  installFakeWorker({ slowBoot: true });
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  await tick();
  started[0].onerror({});
  assert.equal(await runner.ready(), false);
  await tick();
  await tick();
  assert.equal(started.length, 1, "no respawn before it ever worked");
  runner.stop();
});
