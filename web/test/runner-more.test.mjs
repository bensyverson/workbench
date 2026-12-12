// The run worker's own frames: work a live call left is done inside the worker in later tasks, and each slice's frame comes
// to the page unasked (`{ more: true, buf }`). The runner hands them on; a slice that traps costs the worker, as a trap in a
// call does. A fake Worker stands in (node has none).
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRunner } from "../runner.js";

const tick = () => new Promise((r) => setTimeout(r, 5));

/** @type {any[]} */
let started = [];

function installFakeWorker() {
  started = [];
  globalThis.Worker = class {
    constructor() {
      this.dead = false;
      started.push(this);
    }
    reply(m) { if (!this.dead && this.onmessage) this.onmessage({ data: m }); }
    postMessage(m) {
      queueMicrotask(() => { if (!this.dead && m.op === "boot") this.reply({ id: m.id, ready: true }); });
    }
    terminate() { this.dead = true; }
  };
  globalThis.URL.createObjectURL = () => "blob:x";
}

test("a frame the worker posts unasked reaches the page's hook, in order", async () => {
  installFakeWorker();
  const got = [];
  const runner = createRunner(() => "", new ArrayBuffer(8), { onFrame: (buf) => got.push(new Uint8Array(buf)[0]) });
  runner.spawn();
  assert.equal(await runner.ready(), true);
  const w = started[0];
  w.reply({ id: 0, more: true, buf: Uint8Array.of(1).buffer });
  w.reply({ id: 0, more: true, buf: Uint8Array.of(2).buffer });
  assert.deepEqual(got, [1, 2]);
  runner.stop();
});

test("a frame from a worker that has been replaced is not heard", async () => {
  installFakeWorker();
  const got = [];
  const runner = createRunner(() => "", new ArrayBuffer(8), { onFrame: (buf) => got.push(buf) });
  runner.spawn();
  await runner.ready();
  const old = started[0];
  runner.spawn();
  await runner.ready();
  old.reply({ id: 0, more: true, buf: Uint8Array.of(1).buffer });
  assert.deepEqual(got, []);
  runner.stop();
});

test("a slice that traps replaces the worker, and answers a run still out as failed", async () => {
  installFakeWorker();
  const got = [];
  const runner = createRunner(() => "", new ArrayBuffer(8), { onFrame: (buf) => got.push(buf) });
  runner.spawn();
  await runner.ready();
  const run = runner.run(1, Uint8Array.of(1));
  await tick();
  started[0].reply({ id: 0, more: true, trap: "unreachable", panic: "the core panicked" });
  assert.deepEqual(await run, { failed: "the core panicked" });
  await tick();
  assert.equal(started.length, 2, "a fresh worker is started");
  assert.deepEqual(got, []);
  runner.stop();
});

test("a runner made without hooks still takes the frames and drops them", async () => {
  installFakeWorker();
  const runner = createRunner(() => "", new ArrayBuffer(8));
  runner.spawn();
  await runner.ready();
  started[0].reply({ id: 0, more: true, buf: Uint8Array.of(1).buffer });
  runner.stop();
});

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

test("a slice after the first that never posts its frame replaces the worker, as a call with no answer does", async () => {
  installFakeWorker();
  let lost = 0;
  const frames = [];
  const runner = createRunner(() => "", new ArrayBuffer(8), { watchdogMs: 30, onLost: () => { lost++; }, onFrame: (b) => frames.push(b) });
  runner.spawn();
  await runner.ready();
  const old = started[0];
  // the call answered and left work (`again`); the first slice's frame comes and asks for another
  const asked = runner.call("liveshow", []);
  old.reply({ id: 1, buf: Uint8Array.of(1).buffer, again: true });
  await asked;
  old.reply({ id: 0, more: true, buf: Uint8Array.of(2).buffer, again: true });
  assert.equal(frames.length, 1);
  await sleep(80);
  assert.equal(lost, 1, "the slice that never came is a lost worker");
  assert.equal(old.dead, true);
  runner.stop();
});

test("a call's answer that leaves work starts the watch on the slice that should follow", async () => {
  installFakeWorker();
  let lost = 0;
  const runner = createRunner(() => "", new ArrayBuffer(8), { watchdogMs: 30, onLost: () => { lost++; } });
  runner.spawn();
  await runner.ready();
  const asked = runner.call("liveshow", []);
  started[0].reply({ id: 1, buf: Uint8Array.of(1).buffer, again: true });
  await asked;
  await sleep(80);
  assert.equal(lost, 1);
  runner.stop();
});

test("a slice frame that asks for no more ends the watch", async () => {
  installFakeWorker();
  let lost = 0;
  const runner = createRunner(() => "", new ArrayBuffer(8), { watchdogMs: 30, onLost: () => { lost++; } });
  runner.spawn();
  await runner.ready();
  const w = started[0];
  w.reply({ id: 0, more: true, buf: Uint8Array.of(1).buffer, again: true });
  w.reply({ id: 0, more: true, buf: Uint8Array.of(2).buffer });
  await sleep(80);
  assert.equal(lost, 0);
  runner.stop();
});

test("each slice's frame re-arms the watch: slices that each arrive in time are not lost", async () => {
  installFakeWorker();
  let lost = 0;
  const runner = createRunner(() => "", new ArrayBuffer(8), { watchdogMs: 40, onLost: () => { lost++; } });
  runner.spawn();
  await runner.ready();
  const w = started[0];
  for (let i = 0; i < 5; i++) {
    w.reply({ id: 0, more: true, buf: Uint8Array.of(i).buffer, again: true });
    await sleep(20);
  }
  assert.equal(lost, 0);
  runner.stop();
});

// leaf 481KL9: a job whose report the page handed on may be held by the run worker (deferred for the store or a replay), so
// the core still has it out; a worker lost with no run pending must let the page say that job died (`takeHeld`).
async function runnerWithReportedJob(hooks = {}) {
  installFakeWorker();
  const runner = createRunner(() => "", new ArrayBuffer(8), hooks);
  runner.spawn();
  await runner.ready();
  const run = runner.run(7, Uint8Array.of(1));
  await tick();
  started[0].reply({ id: 1, buf: Uint8Array.of(9).buffer });
  assert.ok((await run).report);
  return runner;
}

test("a trap in a live call, with no run pending, reports the last reported job as held", async () => {
  let replaced = 0;
  const runner = await runnerWithReportedJob({ onReplaced: () => { replaced++; } });
  const asked = runner.call("liveframe", [0]);
  await tick();
  started[0].reply({ id: 2, trap: "unreachable", panic: "x" });
  await asked;
  assert.equal(replaced, 1);
  assert.equal(runner.takeHeld(), 7);
  assert.equal(runner.takeHeld(), null, "said once");
  runner.stop();
});

test("a worker that dies after its job's report, with no run pending, reports the job as held", async () => {
  let replaced = 0;
  const runner = await runnerWithReportedJob({ onReplaced: () => { replaced++; } });
  started[0].onerror({});
  assert.equal(replaced, 1, "the page is told the worker is gone");
  assert.equal(runner.takeHeld(), 7);
  runner.stop();
});

test("a watchdog loss with no run pending reports the held job", async () => {
  installFakeWorker();
  const runner = createRunner(() => "", new ArrayBuffer(8), { watchdogMs: 20 });
  runner.spawn();
  await runner.ready();
  const run = runner.run(7, Uint8Array.of(1));
  await tick();
  started[0].reply({ id: 1, buf: Uint8Array.of(9).buffer });
  await run;
  void runner.call("liveframe", [0]);
  await sleep(60);
  assert.equal(runner.takeHeld(), 7);
  runner.stop();
});

test("a run still pending when the worker is replaced is answered failed, and nothing is held", async () => {
  installFakeWorker();
  const runner = createRunner(() => "", new ArrayBuffer(8));
  runner.spawn();
  await runner.ready();
  const run = runner.run(7, Uint8Array.of(1));
  await tick();
  started[0].reply({ id: 0, more: true, trap: "unreachable", panic: "p" });
  assert.deepEqual(await run, { failed: "p" });
  assert.equal(runner.takeHeld(), null);
  runner.stop();
});

test("a core restart forgets the held job", async () => {
  const runner = await runnerWithReportedJob();
  runner.reset();
  assert.equal(runner.takeHeld(), null);
  runner.stop();
});
