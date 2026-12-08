// rev64b-run's probes of the slice watch (c7697eb2's web/runner.js `armSlices`).
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRunner } from "../runner.js";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
/** @type {any[]} */
let started = [];

function installFakeWorker() {
  started = [];
  globalThis.Worker = class {
    constructor() {
      this.dead = false;
      this.posted = [];
      started.push(this);
    }
    reply(m) { if (!this.dead && this.onmessage) this.onmessage({ data: m }); }
    postMessage(m) {
      this.posted.push(m);
      queueMicrotask(() => { if (!this.dead && m.op === "boot") this.reply({ id: m.id, ready: true }); });
    }
    terminate() { this.dead = true; }
  };
  globalThis.URL.createObjectURL = () => "blob:x";
}

async function armed(watchdogMs, hooks = {}) {
  installFakeWorker();
  const seen = { lost: 0 };
  const runner = createRunner(() => "", new ArrayBuffer(8), { watchdogMs, onLost: () => { seen.lost++; }, ...hooks });
  runner.spawn();
  await runner.ready();
  started[0].reply({ id: 0, more: true, buf: Uint8Array.of(1).buffer, again: true });
  return { runner, seen, w: started[0] };
}

test("a reset ends the slice watch", async () => {
  const { runner, seen } = await armed(30);
  runner.reset();
  await sleep(80);
  assert.equal(seen.lost, 0);
  runner.stop();
});

test("a trap in a slice ends the watch (no second loss for the same worker)", async () => {
  const { runner, seen, w } = await armed(30);
  w.reply({ id: 0, more: true, trap: "boom", panic: "" });
  await sleep(80);
  assert.equal(seen.lost, 0, "the trap replaced the worker; the watch must not also fire");
  runner.stop();
});

test("a slice message with no frame and no more owed ends the watch", async () => {
  const { runner, seen, w } = await armed(30);
  w.reply({ id: 0, more: true, again: false });
  await sleep(80);
  assert.equal(seen.lost, 0);
  runner.stop();
});

test("the worker the watch fired for is replaced once, and the new worker is not watched", async () => {
  const { runner, seen } = await armed(30);
  await sleep(80);
  assert.equal(seen.lost, 1);
  assert.equal(started.length, 2);
  await sleep(80);
  assert.equal(seen.lost, 1, "no timer is left to fire again");
  runner.stop();
});

test("a healthy long call while a slice is owed is not lost", async () => {
  // the worker runs a call posted after a slice was owed first, so the owed slice cannot come while the call does
  const { runner, seen, w } = await armed(60);
  await sleep(30);
  const asked = runner.call("liveaction", []);
  const id = w.posted.at(-1).id;
  await sleep(40); // 70 ms after the slice watch was armed, 40 ms into the call (its own watch: 60)
  w.reply({ id, buf: Uint8Array.of(1).buffer });
  await asked;
  assert.equal(seen.lost, 0, "a call that answered in time cost the worker");
  runner.stop();
});

test("an answer to a call re-arms the slice watch: a dead slice loop is still caught, one watchdog later", async () => {
  const { runner, seen, w } = await armed(60);
  await sleep(30);
  const asked = runner.call("liveaction", []);
  w.reply({ id: w.posted.at(-1).id, buf: Uint8Array.of(1).buffer });
  await asked;
  assert.equal(seen.lost, 0, "the call answered in time");
  await sleep(120); // no slice message ever comes
  assert.equal(seen.lost, 1, "the slice owed never came, and the answer did not excuse it");
  runner.stop();
});

test("a call that answers near the watchdog re-arms the slice watch, so the slice after it is not lost", async () => {
  const { runner, seen, w } = await armed(60);
  const asked = runner.call("liveaction", []);
  await sleep(50); // the call took 50 of its 60 ms; the slice watch was armed 50 ms ago
  w.reply({ id: w.posted.at(-1).id, buf: Uint8Array.of(1).buffer });
  await asked;
  await sleep(30); // 80 ms since the slice watch was first armed, 30 since the answer: the slice comes
  w.reply({ id: 0, more: true, buf: Uint8Array.of(2).buffer, again: false });
  await sleep(80);
  assert.equal(seen.lost, 0, "the slice came within the watchdog of the answer");
  runner.stop();
});
