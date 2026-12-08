// Review probes for web/frame-pace.js (rev68c).
import { test } from "node:test";
import assert from "node:assert/strict";
import { createFramePace } from "../frame-pace.js";

function rig() {
  let t = 0;
  const callbacks = [];
  const sent = [];
  const pace = createFramePace({
    requestFrame: (cb) => callbacks.push(cb),
    now: () => t,
    send: (wallMs) => new Promise((resolve, reject) => sent.push({ wallMs, resolve, reject })),
  });
  const tick = (at) => {
    t = at;
    for (const cb of callbacks.splice(0)) cb(at);
  };
  const answer = async (at, fail = false) => {
    t = at;
    const s = sent.find((x) => !x.done);
    s.done = true;
    if (fail) s.reject(new Error("lost"));
    else s.resolve();
    await new Promise((r) => setImmediate(r));
  };
  return { pace, tick, answer, sent };
}

test("a rejected frame releases the slot, and the frames go on", async () => {
  const r = rig();
  const keep = console.error;
  console.error = () => {};
  try {
    r.pace.set(true);
    r.tick(0);
    await r.answer(4, true);
    r.tick(9);
    assert.equal(r.sent.length, 2, "the next frame goes after the failed one's rest");
  } finally {
    console.error = keep;
  }
});

test("frames turned off and on while one is in flight still go once it is answered", async () => {
  const r = rig();
  r.pace.set(true);
  r.tick(0);
  r.pace.set(false);
  r.pace.set(true);
  await r.answer(2);
  r.tick(5);
  assert.equal(r.sent.length, 2);
});

// One answer that waited behind a long call (a build, a debugger trace) is not a measure of what a frame costs: the rest
// after it should be bounded, or the display freezes for as long as that call took.
test("one very late answer does not silence the frames for as long again", async () => {
  const r = rig();
  r.pace.set(true);
  r.tick(0);
  await r.answer(5000);
  r.tick(5016);
  r.tick(6000);
  assert.equal(r.sent.length, 2, "a frame goes within a second of a late answer");
});
