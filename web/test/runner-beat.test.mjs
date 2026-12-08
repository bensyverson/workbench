// A slow run stays alive (leaf UMQGmf and its design doc): the watchdog fires on silence, not
// on answer time, so a call or job that runs for many watchdog periods while its worker beats is answered, not lost; a
// worker that falls silent is still lost one watchdog after its last word. And the runner says when the worker has owed
// the page an answer past `UPDATING_MS` (`onBusy`), which the page draws as the views' "updating" mark. The watchdog
// is shortened here, so the proof scales to a 60 s update without a 60 s test. A hand-driven fake Worker stands in.
import { test } from "node:test";
import assert from "node:assert/strict";
import { UPDATING_MS, WATCHDOG_MS, createRunner } from "../runner.js";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Workers started, newest last; each keeps what the page posted to it and answers only when the test says. */
let started = [];

function installFakeWorker() {
  started = [];
  globalThis.Worker = class {
    constructor() {
      /** @type {any[]} */
      this.posted = [];
      this.dead = false;
      started.push(this);
    }
    /** @param {any} m */
    say(m) { if (!this.dead && this.onmessage) this.onmessage({ data: m }); }
    /** @param {any} m */
    postMessage(m) {
      if (m.op === "boot") queueMicrotask(() => this.say({ id: m.id, ready: true }));
      else this.posted.push(m);
    }
    terminate() { this.dead = true; }
  };
}

const W = 120;

/** A runner on a fresh fake worker, booted. */
async function booted(hooks = {}) {
  installFakeWorker();
  const runner = createRunner(() => "", new ArrayBuffer(8), { watchdogMs: W, ...hooks });
  runner.spawn();
  await runner.ready();
  return { runner, worker: started[0] };
}

/** Beats from `worker` every `every` ms for `total` ms. */
async function beatFor(worker, total, every) {
  for (let t = 0; t < total; t += every) {
    await sleep(every);
    worker.say({ beat: true });
  }
}

test("a live call that runs for several watchdog periods while its worker beats is answered, not lost", async () => {
  let lost = 0;
  const { runner, worker } = await booted({ onLost: () => { lost++; } });
  const answer = runner.call("liveevent", [new Uint8Array(4)]);
  await beatFor(worker, 4 * W, W / 3);
  assert.equal(lost, 0, "a beating worker is alive however long the call takes");
  assert.equal(started.length, 1, "and is not replaced");
  const buf = new ArrayBuffer(16);
  worker.say({ id: worker.posted[0].id, buf });
  assert.equal((await answer).buf, buf, "the slow call's answer lands");
  runner.stop();
});

test("a job that runs for several watchdog periods while its worker beats reports, not lost", async () => {
  let lost = 0;
  const { runner, worker } = await booted({ onLost: () => { lost++; } });
  const res = runner.run(7, new Uint8Array(4));
  await sleep(0);
  await beatFor(worker, 4 * W, W / 3);
  const report = new ArrayBuffer(16);
  worker.say({ id: worker.posted[0].id, buf: report });
  assert.deepEqual(await res, { report });
  assert.equal(lost, 0);
  runner.stop();
});

test("a worker that falls silent is lost one watchdog after its last word, not after the call's post", async () => {
  /** @type {number[]} */
  const lostAt = [];
  const { runner, worker } = await booted({ onLost: () => { lostAt.push(performance.now()); } });
  const answer = runner.call("liveevent", [new Uint8Array(4)]);
  await beatFor(worker, 2 * W, W / 3);
  const silentFrom = performance.now();
  await sleep(2 * W);
  assert.equal(lostAt.length, 1, "silence past the watchdog loses the worker");
  assert.ok(lostAt[0] - silentFrom >= W - 5, `lost ${Math.round(lostAt[0] - silentFrom)} ms after the last beat`);
  assert.deepEqual(await answer, {}, "the call is answered with nothing");
  assert.ok(worker.dead && started.length === 2, "and the worker replaced");
  runner.stop();
});

test("a beat with nothing owed arms no watchdog", async () => {
  let lost = 0;
  const { runner, worker } = await booted({ onLost: () => { lost++; } });
  worker.say({ beat: true });
  await sleep(2 * W);
  assert.equal(lost, 0);
  runner.stop();
});

test("onBusy says when the worker has owed an answer past UPDATING_MS, and when it owes none; a quick answer never says", async () => {
  /** @type {boolean[]} */
  const busy = [];
  const { runner, worker } = await booted({ onBusy: (/** @type {boolean} */ on) => busy.push(on), updatingMs: 40 });
  const quick = runner.call("liveevent", [new Uint8Array(4)]);
  worker.say({ id: worker.posted[0].id, buf: new ArrayBuffer(8) });
  await quick;
  await sleep(80);
  assert.deepEqual(busy, [], "an answer inside the time draws no mark");
  const slow = runner.call("liveevent", [new Uint8Array(4)]);
  await sleep(80);
  assert.deepEqual(busy, [true], "busy once the call has waited past the time");
  worker.say({ id: worker.posted[1].id, buf: new ArrayBuffer(8) });
  await slow;
  assert.deepEqual(busy, [true, false], "not busy once nothing is owed");
  runner.stop();
});

test("the defaults: a quarter second before a view is marked, and the watchdog well past a beat's interval", () => {
  assert.equal(UPDATING_MS, 250);
  assert.ok(WATCHDOG_MS >= 10 * 250, "many beats fit in one watchdog");
});
