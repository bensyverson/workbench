// A job made for a run worker since thrown away is never posted (bench/HOST.md `[host.outcome]`): it holds what the
// editor core had for that worker, not the writes handed over since, so a fresh one would send them again. The page is
// told it was dropped, and the editor core makes it again.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRunner } from "../runner.js";
import { makeCore } from "../host.js";
import { instantiateCore } from "./wasm.mjs";

const tick = () => new Promise((r) => setTimeout(r, 5));

/** Workers started, newest last; each holds what was posted to it. @type {any[]} */
let started = [];
globalThis.URL.createObjectURL = () => "blob:x";
globalThis.Worker = class {
  constructor() {
    this.dead = false;
    /** The jobs posted, each by the message's id. @type {any[]} */
    this.jobs = [];
    started.push(this);
  }
  reply(m) { queueMicrotask(() => { if (!this.dead) this.onmessage({ data: m }); }); }
  postMessage(m) {
    if (m.op === "boot") return this.reply({ id: m.id, ready: true });
    if (m.op === "runjob") return this.jobs.push(m);
    this.reply({ id: m.id, trap: "boom" });
  }
  terminate() { this.dead = true; }
};

const bytes = Uint8Array.of(1);
const posted = () => started.flatMap((w) => w.jobs);

async function fresh(hooks) {
  started = [];
  const runner = createRunner(() => "", new ArrayBuffer(8), hooks);
  runner.spawn();
  await runner.ready();
  return runner;
}

test("a job waiting when the watchdog takes the worker is dropped, not posted to the next", async () => {
  const told = [];
  const runner = await fresh({ watchdogMs: 20, onReplaced: () => told.push("replaced"), onLost: () => told.push("lost") });
  const out = runner.run(1, bytes, 0);
  await tick();
  const waiting = runner.run(2, bytes, 0).then((r) => { told.push("dropped"); return r; });
  assert.deepEqual(await out, { lost: true });
  assert.deepEqual(await waiting, { dropped: true, replaced: 1 });
  assert.deepEqual(told, ["replaced", "lost", "dropped"], "the core hears of the loss before the drop");
  await tick();
  assert.equal(posted().length, 1);
  runner.stop();
});

test("a job waiting when a live call traps is dropped, and one made after is posted", async () => {
  const runner = await fresh();
  void runner.run(1, bytes, 0);
  await tick();
  const waiting = runner.run(2, bytes, 0);
  void runner.call("liveframe", [0]);
  assert.deepEqual(await waiting, { dropped: true, replaced: 1 });
  void runner.run(3, bytes, 1);
  await runner.ready();
  await tick();
  assert.equal(posted().length, 2);
  assert.equal(started[1].jobs.length, 1, "in the fresh worker");
  runner.stop();
});

test("a job that arrives after the loss, made before the core heard of it, is dropped", async () => {
  const runner = await fresh();
  void runner.call("liveframe", [0]);
  await tick();
  assert.deepEqual(await runner.run(1, bytes, 0), { dropped: true, replaced: 1 });
  assert.equal(posted().length, 0);
  runner.stop();
});

test("a core restart starts the count over", async () => {
  const runner = await fresh();
  void runner.call("liveframe", [0]);
  await tick();
  runner.reset();
  runner.spawn();
  await runner.ready();
  void runner.run(1, bytes, 0);
  await tick();
  assert.equal(posted().length, 1);
  runner.stop();
});

test("the core takes the word of a dropped job: with none out it says nothing", async () => {
  const { instance } = await instantiateCore();
  const core = makeCore(instance.exports);
  core.run("init", []);
  assert.equal(core.run("rundropped", [1, 1, 0]).buf, 0);
});
