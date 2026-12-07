// rev64-audio's probes of web/audio.js (21b10edc): fake browser parts, as web/test/audio.test.mjs.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createAudio } from "../audio.js";

function fakes({ throwOnConstruct = false } = {}) {
  const contexts = [];
  const nodes = [];
  class AudioContext {
    constructor(opts) {
      if (throwOnConstruct) throw new Error("NotSupportedError: sample rate");
      this.opts = opts; this.currentTime = 0; this.destination = {};
      this.audioWorklet = { addModule: async () => {} };
      contexts.push(this);
    }
    async resume() {}
    async close() {}
  }
  class AudioWorkletNode {
    constructor() { this.port = { onmessage: null, postMessage() {} }; nodes.push(this); }
    connect() {}
    disconnect() {}
  }
  return {
    contexts, nodes,
    env: {
      AudioContext, AudioWorkletNode,
      Blob: class { constructor(p, o) { this.p = p; this.o = o; } },
      URL: { createObjectURL: () => "blob:fake", revokeObjectURL() {} },
      protocol: "https:", setTimer: () => 1, clearTimer() {},
    },
  };
}

const settle = () => new Promise((r) => setTimeout(r, 0));

test("a browser that refuses the Program's sample rate does not throw out of format() or gesture()", () => {
  const f = fakes({ throwOnConstruct: true });
  const said = [];
  const audio = createAudio({ ...f.env, now: () => 0, pull: async () => {}, underruns() {}, say: (m) => said.push(m) });
  // format() runs inside the relay's loop over a frame's requests; a throw there drops the frame's other requests
  assert.doesNotThrow(() => { audio.format(8000, 1, 256); audio.gesture(); });
});

test("a format change while a pull is out never leaves two pulls in flight", async () => {
  const f = fakes();
  const pulls = [];
  const audio = createAudio({
    ...f.env, now: () => 0, underruns() {}, say() {},
    pull: (n) => new Promise((res) => pulls.push({ n, res })),
  });
  audio.format(48000, 1, 256);
  audio.gesture();
  await settle();
  f.nodes[0].port.onmessage({ data: { fill: 0, under: 0 } });
  assert.equal(pulls.length, 1);
  // the run's rate changed (an edit): the first output closes, a second opens, the first pull has not come back
  audio.format(44100, 1, 256);
  await settle();
  f.nodes[1].port.onmessage({ data: { fill: 0, under: 0 } });
  const open = pulls.filter((p) => !p.done);
  // resolve the first pull: it must not clear the second's in-flight mark
  pulls[0].res();
  pulls[0].done = true;
  await settle();
  f.nodes[1].port.onmessage({ data: { fill: 0, under: 0 } });
  const outstanding = pulls.filter((p) => !p.done).length;
  assert.ok(open.length <= 2);
  assert.equal(outstanding, 1, `pulls in flight: ${outstanding}`);
});
