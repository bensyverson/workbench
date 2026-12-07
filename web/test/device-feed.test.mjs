// What the page forwards of devices to the live views: the core's request names the devices, the first gesture goes
// to the core (which gates the records) and starts MIDI, a pad is read once a frame and sent only when it changed.
import { test } from "node:test";
import assert from "node:assert/strict";
import { EVENT } from "../abi.js";
import { createDeviceFeed } from "../device-feed.js";

/** A rig: a pad that the test moves, MIDI inputs, the events sent and the frames asked for. */
function rig() {
  const sent = [];
  const frames = [];
  let pad = null;
  const inputs = new Map([["a", { onmidimessage: null }]]);
  const navigator = {
    getGamepads: () => [pad],
    requestMIDIAccess: async () => ({ inputs, onstatechange: null }),
  };
  const feed = createDeviceFeed({ navigator, send: (bytes) => sent.push(bytes), requestFrame: (cb) => frames.push(cb), now: () => 5 });
  return { feed, sent, frames, inputs, setPad: (p) => { pad = p; } };
}

/** The kind and value of an encoded event (`EVENT_WORDS`: kind at word 2, lengths at 9 and 10, head of 11 words and the `under` list). */
function decodeEvent(bytes) {
  const w = new Uint32Array(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength));
  const at = (11 + w[10]) * 4;
  return { kind: w[2], value: new TextDecoder().decode(bytes.subarray(at, at + w[9])) };
}

const payload = (bytes) => JSON.parse(decodeEvent(bytes).value);

test("no device is read until the core names one", async () => {
  const { feed, frames } = rig();
  feed.gesture();
  assert.equal(frames.length, 0, "nothing polls");
});

test("the first gesture is forwarded once, and a pad is sent when it changes, not every frame", () => {
  const { feed, sent, frames, setPad } = rig();
  feed.want({ gamepad: true, midi: false });
  feed.gesture();
  feed.gesture();
  assert.deepEqual(sent.map((b) => decodeEvent(b).kind), [EVENT.GESTURE], "once");
  setPad({ connected: true, buttons: [{ pressed: true }], axes: [0.5] });
  frames.shift()();
  frames.shift()();
  const pads = sent.filter((b) => decodeEvent(b).kind === EVENT.GAMEPAD);
  assert.equal(pads.length, 1, "the second frame changed nothing");
  assert.deepEqual(payload(pads[0]), { t: 5, buttons: [true], axes: [0.5] });
});

test("views opened after the gesture are told of it again", () => {
  const { feed, sent } = rig();
  feed.gesture();
  feed.reopened();
  assert.deepEqual(sent.map((b) => decodeEvent(b).kind), [EVENT.GESTURE, EVENT.GESTURE]);
});

test("MIDI is asked for only after the gesture, and each message is forwarded raw", async () => {
  const { feed, sent, inputs } = rig();
  feed.want({ gamepad: false, midi: true });
  assert.equal(inputs.get("a").onmidimessage, null, "no prompt before the gesture");
  feed.gesture();
  await new Promise((r) => setTimeout(r, 0));
  inputs.get("a").onmidimessage({ data: Uint8Array.of(176, 74, 100), timeStamp: 12 });
  const midi = sent.filter((b) => decodeEvent(b).kind === EVENT.MIDI);
  assert.deepEqual(payload(midi[0]), { t: 12, bytes: [176, 74, 100] });
});
