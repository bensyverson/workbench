// The display frames the page sends the run worker (leaf loRuJ5): one in flight, the latest time wins, and after each
// answer the next waits as long as the last took, so frames hold at most about half the worker and an audio pull waits
// behind at most one frame.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createFramePace } from "../frame-pace.js";

/** A rig on a clock the test moves: the browser's frame callbacks, and the frames sent, each answered by the test. */
function rig() {
  let t = 0;
  const callbacks = [];
  const sent = [];
  const pace = createFramePace({
    requestFrame: (cb) => callbacks.push(cb),
    now: () => t,
    send: (wallMs) => new Promise((resolve, reject) => sent.push({ wallMs, resolve, reject })),
  });
  /** Runs the browser's frame at `at` ms. */
  const tick = (at) => {
    t = at;
    const cbs = callbacks.splice(0);
    for (const cb of cbs) cb(at);
  };
  /** Answers the frame in flight at `at` ms. */
  const answer = async (at, fail = false) => {
    t = at;
    const s = sent.find((x) => !x.done);
    s.done = true;
    if (fail) s.reject(new Error("lost"));
    else s.resolve();
    await new Promise((r) => setImmediate(r));
  };
  return { pace, tick, answer, sent, callbacks, at: (ms) => { t = ms; } };
}

test("while on, a browser frame sends its time; off, nothing is asked for", () => {
  const r = rig();
  assert.equal(r.callbacks.length, 0);
  r.pace.set(true);
  r.tick(10);
  assert.deepEqual(r.sent.map((s) => s.wallMs), [10]);
  r.pace.set(false);
  r.tick(27);
  assert.equal(r.callbacks.length, 0, "no frame asked for while off");
  assert.equal(r.sent.length, 1);
});

test("one frame is in flight: the frames that fire meanwhile send nothing", async () => {
  const r = rig();
  r.pace.set(true);
  r.tick(0);
  r.tick(16);
  r.tick(33);
  assert.deepEqual(r.sent.map((s) => s.wallMs), [0]);
});

test("after an answer the next frame waits as long as the last took, then the latest time goes", async () => {
  const r = rig();
  r.pace.set(true);
  r.tick(0);
  r.tick(16);
  await r.answer(20); // took 20 ms: none before 40
  r.tick(33);
  assert.equal(r.sent.length, 1, "33 is within the rest");
  r.tick(50);
  assert.deepEqual(r.sent.map((s) => s.wallMs), [0, 50]);
});

test("a cheap frame is sent at every browser frame", async () => {
  const r = rig();
  r.pace.set(true);
  for (let i = 0; i < 10; i++) {
    r.tick(i * 16);
    await r.answer(i * 16 + 3);
  }
  assert.equal(r.sent.length, 10);
});

test("frames that cost more than a frame hold at most about half the time", async () => {
  const r = rig();
  r.pace.set(true);
  let busy = 0;
  let t = 0;
  for (let i = 0; i < 600; i++) {
    t = i * (1000 / 60);
    const before = r.sent.length;
    r.tick(t);
    if (r.sent.length > before) {
      // a frame that costs 25 ms
      await r.answer(t + 25);
      busy += 25;
    }
  }
  assert.ok(busy / t <= 0.55, `frames held ${(busy / t * 100).toFixed(0)}% of the time`);
  assert.ok(busy / t >= 0.3, `but still went: ${(busy / t * 100).toFixed(0)}%`);
});

test("a frame that failed does not stop the frames", async () => {
  const r = rig();
  r.pace.set(true);
  r.tick(0);
  await r.answer(2, true);
  r.tick(16);
  assert.deepEqual(r.sent.map((s) => s.wallMs), [0, 16]);
});

test("turned off and on again, frames go on without a second loop", async () => {
  const r = rig();
  r.pace.set(true);
  r.pace.set(false);
  r.pace.set(true);
  r.pace.set(true);
  assert.equal(r.callbacks.length, 1, "one frame asked for");
  r.tick(5);
  assert.deepEqual(r.sent.map((s) => s.wallMs), [5]);
});
