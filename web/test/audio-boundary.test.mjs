// Audio out over the built wasm (leaf hWZ0LG): the FM voice bank (fixtures/fm.bench, the page dogfood's kept leg) opened on
// the run worker's instance as the page opens it. The run tells the page what it plays (`AUDIO_FORMAT`); the page's pull
// makes the next blocks on the run's grid (`AUDIO_BLOCKS`, f32); a MIDI key sounds in the next block pulled; and two
// instances given the same inputs make the very same bytes (replay is deterministic in wasm as it is natively).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { instantiateCore } from "./wasm.mjs";
import { EVENT, REQUEST, encodeEvent, readFrame } from "../abi.js";
import { requestsOf } from "../dom.js";
import { makeCore } from "../host.js";
import { docArgs } from "./docArgs.mjs";

const FM = readFileSync(fileURLToPath(new URL("./fixtures/fm.bench", import.meta.url)), "utf8");

/** The editor core and a run worker instance with the FM text settled and run. */
async function opened() {
  const editor = makeCore((await instantiateCore()).instance.exports);
  const runner = makeCore((await instantiateCore()).instance.exports);
  const send = (core, op, ...args) => core.run(op, args).buf;
  send(editor, "init");
  send(editor, "loadTexts", ...docArgs("fm.bench", FM, 0));
  const settled = readFrame(send(editor, "tick", 400));
  const r = requestsOf(settled).find((q) => q.kind === REQUEST.RUN);
  const report = send(runner, "runjob", settled.blob.slice(r.a, r.a + r.b));
  readFrame(send(editor, "report", report));
  return { runner, send };
}

const gesture = encodeEvent({ node: 0, target: 0, kind: EVENT.GESTURE });
const midi = (...bytes) => encodeEvent({ node: 0, target: 0, kind: EVENT.MIDI, value: JSON.stringify({ t: 0, bytes }) });

/** The f32 samples of the AUDIO_BLOCKS request in a frame buffer, or null when it carries none. */
function blocksOf(buf) {
  if (!buf) return null;
  const f = readFrame(buf);
  const r = requestsOf(f).find((q) => q.kind === REQUEST.AUDIO_BLOCKS);
  if (!r) return null;
  const bytes = f.blob.slice(r.c, r.c + r.d);
  return { channels: r.a, block: r.b, samples: new Float32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4) };
}

test("the run says what it plays when its views open, once", async () => {
  const { runner, send } = await opened();
  const shown = readFrame(send(runner, "liveshow", 0));
  const format = requestsOf(shown).find((q) => q.kind === REQUEST.AUDIO_FORMAT);
  assert.ok(format, "an AUDIO_FORMAT request");
  assert.deepEqual([format.a, format.b, format.c], [48000, 1, 256]);
  const again = send(runner, "liveshow", 0);
  assert.ok(!again || !requestsOf(readFrame(again)).some((q) => q.kind === REQUEST.AUDIO_FORMAT), "told when it changes, not at every frame");
});

test("a pull makes that many blocks and a key sounds in the next one", async () => {
  const { runner, send } = await opened();
  send(runner, "liveshow", 0);
  send(runner, "liveevent", gesture);
  const quiet = blocksOf(send(runner, "liveaudiopull", 4));
  assert.deepEqual([quiet.channels, quiet.block, quiet.samples.length], [1, 256, 4 * 256]);
  assert.ok(quiet.samples.every((x) => x === 0), "no key yet: silence");
  send(runner, "liveevent", midi(0x90, 69, 100));
  const heard = blocksOf(send(runner, "liveaudiopull", 8));
  assert.equal(heard.samples.length, 8 * 256);
  assert.ok(heard.samples.some((x) => Math.abs(x) > 0.01), "the key is heard");
  assert.ok(heard.samples.every((x) => Number.isFinite(x) && Math.abs(x) <= 1));
  assert.ok(heard.samples.slice(0, 256).some((x) => x !== 0), "in the very next block");
});

test("two instances given the same inputs make the very same samples", async () => {
  const play = async () => {
    const { runner, send } = await opened();
    send(runner, "liveshow", 0);
    send(runner, "liveevent", gesture);
    const out = [blocksOf(send(runner, "liveaudiopull", 3)).samples];
    send(runner, "liveevent", midi(0x90, 60, 90));
    out.push(blocksOf(send(runner, "liveaudiopull", 16)).samples);
    send(runner, "liveevent", midi(0x80, 60, 0));
    out.push(blocksOf(send(runner, "liveaudiopull", 16)).samples);
    return out.map((s) => [...s].map((x) => Math.fround(x)));
  };
  const a = await play();
  const b = await play();
  assert.deepEqual(a, b);
  assert.ok(a[1].some((x) => x !== 0));
});

test("underruns the page counts reach the status line", async () => {
  const { runner, send } = await opened();
  send(runner, "liveshow", 0);
  const f = readFrame(send(runner, "liveaudiounder", 3));
  const text = JSON.stringify(f.patches);
  assert.ok(f.patches.length > 0 || text.length > 0);
  // the status half is drawn as text patches; the count is in one of the frame's strings
  assert.ok(new TextDecoder().decode(f.blob).includes("3 underruns"));
});
