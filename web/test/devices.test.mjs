// Devices forward raw state and bytes and decide nothing; MIDI that is absent or refused is said once.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createDevices, rawPad } from "../devices.js";

test("a pad's buttons become pressed or not and its axes pass as given", () => {
  assert.deepEqual(rawPad({ buttons: [{ pressed: true, value: 1 }, { pressed: false }], axes: [0, -1, 0.25] }), { buttons: [true, false], axes: [0, -1, 0.25] });
  assert.deepEqual(rawPad({}), { buttons: [], axes: [] });
});

test("poll reports the first connected pad, and nothing for none", () => {
  const seen = [];
  const pads = [null, { connected: false, buttons: [], axes: [9] }, { connected: true, buttons: [{ pressed: true }], axes: [1] }];
  const d = createDevices({ navigator: { getGamepads: () => pads }, onPad: (p, t) => seen.push([p, t]), onMidi() {}, onProblem() {} });
  d.poll(16);
  assert.deepEqual(seen, [[{ buttons: [true], axes: [1] }, 16]]);
  pads.length = 0;
  d.poll(32);
  assert.equal(seen.length, 1);
  createDevices({ navigator: {}, onPad: () => assert.fail(), onMidi() {}, onProblem() {} }).poll(1);
});

test("MIDI bytes are forwarded as they came, for inputs plugged in later too, and stop takes them off", async () => {
  const inputs = new Map([["a", { onmidimessage: null }]]);
  const access = { inputs, onstatechange: null };
  const got = [];
  const d = createDevices({ navigator: { requestMIDIAccess: async () => access }, onPad() {}, onMidi: (b, t) => got.push([b, t]), onProblem: () => assert.fail() });
  await d.listen();
  inputs.get("a").onmidimessage({ data: Uint8Array.of(0x90, 60, 127), timeStamp: 5 });
  inputs.set("b", { onmidimessage: null });
  access.onstatechange();
  inputs.get("b").onmidimessage({ data: Uint8Array.of(0xb0, 74, 3), timeStamp: 9 });
  assert.deepEqual(got, [[[0x90, 60, 127], 5], [[0xb0, 74, 3], 9]]);
  d.stop();
  assert.equal(inputs.get("a").onmidimessage, null);
  assert.equal(access.onstatechange, null);
});

test("MIDI absent or refused is said, and a listen that resolves after stop binds nothing", async () => {
  const said = [];
  await createDevices({ navigator: {}, onPad() {}, onMidi() {}, onProblem: (w) => said.push(w) }).listen();
  await createDevices({ navigator: { requestMIDIAccess: async () => { throw new Error("denied"); } }, onPad() {}, onMidi() {}, onProblem: (w) => said.push(w) }).listen();
  assert.match(said[0], /no MIDI/);
  assert.match(said[1], /refused \(denied\)/);
  const input = { onmidimessage: null };
  const d = createDevices({ navigator: { requestMIDIAccess: async () => ({ inputs: new Map([["a", input]]) }) }, onPad() {}, onMidi() {}, onProblem() {} });
  const pending = d.listen();
  d.stop();
  await pending;
  assert.equal(input.onmidimessage, null);
});
