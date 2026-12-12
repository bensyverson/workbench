// The run worker's lifecycle (leaf uE2G9V): an edit never terminates it, the latest job not yet posted wins, and a
// call past the watchdog's time replaces it, after which nothing the old one says is heard. A fake Worker
// stands in (node has none): it runs the page's own driver over the real wasm, in this thread,
// and can hold a job's answer to play a long run.
import { test } from "node:test";
import { docArgs } from "./docArgs.mjs";
import assert from "node:assert/strict";
import { instantiateCore } from "./wasm.mjs";
import { createHost, makeCore } from "../host.js";
import { REQUEST, SAVE_OUTCOME } from "../abi.js";
import { requestsOf } from "../dom.js";
import { createRunner } from "../runner.js";
import { relayFromRun } from "../relay.js";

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
      /** What the page posted to it, by op. @type {string[]} */
      this.ops = [];
      started.push(this);
    }
    reply(m) { if (!this.dead && this.onmessage) this.onmessage({ data: m }); }
    postMessage(m) {
      this.ops.push(m.op);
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
  core.run("loadTexts", docArgs("a.bench", "bench 1\nfn one() -> int { return 1 }\n", 0));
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

test("an edit while a run is in flight does not terminate the run worker: of the jobs waiting, the latest wins", async () => {
  installFakeWorker({ hold: true });
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  const { job, bytes } = await aJob();
  const first = runner.run(job, bytes);
  await tick();
  const w = started[0];
  assert.equal(w.held.length, 1, "the first job is in flight");
  const second = runner.run(job + 1, bytes);
  const third = runner.run(job + 2, bytes);
  assert.deepEqual(await second, { superseded: true }, "a job not yet posted is replaced by a newer one");
  await tick();
  assert.equal(w.posted, 1, "nothing more is posted while a job is out");
  w.held[0]();
  assert.ok((await first).report instanceof ArrayBuffer, "the job in flight answers");
  await tick();
  assert.equal(w.posted, 2, "then the latest job is posted");
  w.held[1]();
  assert.ok((await third).report instanceof ArrayBuffer);
  assert.equal(started.length, 1, "one worker throughout");
  assert.ok(!w.dead, "never terminated");
  runner.stop();
});

test("a call with no answer past the watchdog's time replaces the worker, answers the run as lost and tells the page", async () => {
  installFakeWorker({ hold: true });
  let lost = 0;
  const runner = createRunner(() => "", wasmBytes, { watchdogMs: 30, onLost: () => { lost++; } });
  runner.spawn();
  const { job, bytes } = await aJob();
  const first = runner.run(job, bytes);
  const late = runner.call("liveshow", [0]);
  assert.deepEqual(await first, { lost: true });
  assert.deepEqual(await late, {}, "a live call out in it answers nothing");
  assert.equal(lost, 1, "the page is told once, to ask the editor core for a recovery job");
  assert.ok(started[0].dead, "the hung worker was terminated");
  await runner.ready();
  assert.equal(started.length, 2, "a fresh worker was started");
  started[0].held[0]();
  const next = runner.run(job + 1, bytes);
  await tick();
  started[1].held[0]();
  assert.ok((await next).report instanceof ArrayBuffer, "the fresh worker takes the next job");
  assert.equal(lost, 1, "an answered call starts no watchdog");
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

test("a trapped worker's replacement is told to the page, so the table the old one published is not kept (rev61a)", async () => {
  installFakeWorker({ trap: true });
  let replaced = 0;
  const runner = createRunner(() => "", wasmBytes, { onReplaced: () => replaced++ });
  runner.spawn();
  const { job, bytes } = await aJob();
  await runner.run(job, bytes);
  await tick();
  assert.equal(replaced, 1);
  runner.stop();
});

test("a live call that traps while a run is out answers the run as failed, so it is not left waiting on a worker thrown away", async () => {
  installFakeWorker({ trapLive: true, hold: true });
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  const { job, bytes } = await aJob();
  const run = runner.run(job, bytes);
  await tick();
  await runner.call("liveframe", [1000]);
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
  await host.call("loadTexts", docArgs("a.bench", "bench 1\nfn one() -> int { return 1 }\n", 0));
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
});

test("of the jobs waiting for a worker still starting, only the latest is posted (rev56a)", async () => {
  installFakeWorker({ slowBoot: true });
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  const { job, bytes } = await aJob();
  const first = runner.run(job, bytes);
  await tick();
  assert.equal(started[0].posted, undefined, "the job waits for the worker to be ready");
  const second = runner.run(job + 1, bytes);
  assert.deepEqual(await first, { superseded: true }, "a stale job is never run: it would hold the worker against the next job");
  started[0].finishBoot?.();
  assert.ok((await second).report instanceof ArrayBuffer);
  assert.equal(started[0].posted, 1);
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

test("a live call while the worker is still booting is not posted to it: a real worker has no core yet and would trap, which replaces it again (rev62e)", async () => {
  installFakeWorker({ slowBoot: true });
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  await tick();
  const early = await runner.call("liveframe", [1000]);
  assert.deepEqual(early, {}, "no answer: nothing is up to ask");
  assert.equal(started[0].posted, undefined, "nothing was posted to a worker that has not booted");
  runner.stop();
});

test("the runner says which worker is current, and says none when there is none (e3B3nx)", async () => {
  installFakeWorker();
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  assert.equal(await runner.ready(), true);
  const first = runner.worker();
  assert.ok(first, "a worker is current");
  runner.spawn();
  assert.equal(await runner.ready(), true);
  assert.notEqual(runner.worker(), first, "a replacement is a different worker");
  runner.stop();
  assert.equal(runner.worker(), null, "a stopped runner has no worker");
});

test("a download answer for a worker the page replaced never reaches its replacement (e3B3nx)", async () => {
  installFakeWorker();
  const runner = createRunner(() => "", wasmBytes);
  runner.spawn();
  assert.equal(await runner.ready(), true);
  // the page's relay: the dialog is held open, and the answer would go back through the runner's call
  /** @type {((o: { outcome: number, code: string, message: string }) => void) | null} */
  let held = null;
  const to = {
    worker: () => runner.worker(),
    offer: () => new Promise((res) => { held = res; }),
    live: (op, args) => runner.call(op, args),
    say: () => {},
  };
  const enc = new TextEncoder();
  const name = enc.encode("a.html");
  const body = enc.encode("<!doctype html>");
  const blob = new Uint8Array(name.length + body.length);
  blob.set(name, 0);
  blob.set(body, name.length);
  const f = { blob, str: (off, len) => new TextDecoder().decode(blob.subarray(off, off + len)) };
  const r = { kind: REQUEST.DOWNLOAD, a: 0, b: name.length, c: name.length, d: body.length, e: 0, f: 5 };
  // with no replacement the answer still goes back to the worker that asked
  assert.equal(relayFromRun(f, r, to), true, "the dialog opens");
  held?.({ outcome: SAVE_OUTCOME.SAVED, code: "", message: "" });
  await tick();
  assert.deepEqual(started[0].ops.filter((op) => op !== "boot"), ["livesaved"], "the asking worker hears it");
  // a worker replaced while the dialog is open never hears the answer meant for the lost one
  assert.equal(relayFromRun(f, r, to), true, "the dialog opens again");
  const asked = started[0];
  runner.spawn();
  assert.equal(await runner.ready(), true);
  assert.notEqual(runner.worker(), asked, "the worker that asked was replaced");
  held?.({ outcome: SAVE_OUTCOME.SAVED, code: "", message: "" });
  await tick();
  assert.deepEqual(started[1].ops.filter((op) => op !== "boot"), [], "the replacement never hears the answer for the lost worker");
  runner.stop();
});
