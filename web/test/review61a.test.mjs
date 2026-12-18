// Review probes (rev61a) for the version 9 page words: a download is always answered to the core that asked (it waits on
// the tag), a table the core could not have written is refused, and the work a call left is one loop however many calls
// leave it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { HEADER, MESSAGE_KIND, REQUEST, SAVE_OUTCOME, STRIDE, VERSION, readGpuTable } from "../abi.js";
import { makeCore } from "../host.js";
import { relayFromCore } from "../relay.js";

test("a download the page cannot even offer is still answered to the core, as refused", async () => {
  const sent = [];
  const said = [];
  const to = {
    core: (op, args) => sent.push([op, args]),
    live: () => {},
    keys: () => {},
    storage: { get: () => ({ status: 2, bytes: new Uint8Array(0) }), set: () => true },
    offer: () => Promise.reject(new Error("blocked")),
    say: (text) => said.push(text),
    gpu: {},
  };
  // one DOWNLOAD record: name "a" at blob 0, bytes "b" at 1, tag 9
  const f = { str: (off, len) => "ab".slice(off, off + len), blob: new TextEncoder().encode("ab") };
  assert.ok(relayFromCore(f, { kind: REQUEST.DOWNLOAD, a: 0, b: 1, c: 1, d: 1, e: 1, f: 9 }, to));
  await new Promise((r) => setTimeout(r, 5));
  assert.deepEqual(sent.map((s) => [s[0], s[1][0], s[1][1], s[1][2]]), [["saved", 9, SAVE_OUTCOME.REFUSED, "blocked"]]);
  assert.deepEqual(said, ["a was not saved (blocked)."]);
});

/** A table with one uniform `u` of the given type, size and len, as the core writes it. */
function oneUniform(size, len) {
  const bytes = new Uint8Array(4 * 4 + 1 + 3 * 4);
  const dv = new DataView(bytes.buffer);
  [VERSION, MESSAGE_KIND.GPU_TABLE, 1, 1].forEach((v, i) => dv.setUint32(i * 4, v, true));
  bytes[16] = 0x75;
  [1, size, len].forEach((v, i) => dv.setUint32(17 + i * 4, v, true));
  return bytes;
}

test("a table whose words a draw's byte length cannot address is refused, as the core refuses it", () => {
  assert.throws(() => readGpuTable(oneUniform(4, 0x4000_0001)), /too many words/);
  assert.deepEqual(readGpuTable(oneUniform(4, 0x0fff_ffff)).uniforms, [{ name: "u", ty: 1, size: 4, len: 0x0fff_ffff }]);
});

test("every call that leaves work asks for a loop, and only one loop runs", () => {
  const w = new Uint32Array(HEADER.WORDS + 1 + STRIDE.REQUEST);
  w[HEADER.N_REQUESTS] = 1;
  w[HEADER.WORDS + 1] = REQUEST.MORE;
  const x = { memory: { buffer: w.buffer }, frame_ptr: () => 0, live_continue: () => w.byteLength, panic_len: () => 0 };
  const core = makeCore(x);
  const real = globalThis.setTimeout;
  const queued = [];
  globalThis.setTimeout = (fn) => queued.push(fn);
  try {
    for (let i = 0; i < 3; i++) if (core.run("livecontinue", []).more) core.continueLater(() => {});
    assert.equal(queued.length, 1, "three calls that left work are one loop");
    queued.shift()();
    assert.equal(queued.length, 1, "and the loop goes on");
  } finally {
    globalThis.setTimeout = real;
  }
});
