// web/relay.js carries a fetch to the page's performer (bench/HOST.md `[host.outcome]`): the editor core remembers it
// (`handed`) before the performer hears of it, and the answer goes back only to the run worker that asked. The page
// has no performer today, and then it does nothing at all.
import { test } from "node:test";
import assert from "node:assert/strict";
import { REQUEST } from "../abi.js";
import { relayFromRun } from "../relay.js";
import { makeCore } from "../host.js";
import { instantiateCore } from "./wasm.mjs";

const settle = () => new Promise((r) => setImmediate(r));
const bytes = Uint8Array.of(1, 2, 3);

function frame() {
  const r = { kind: REQUEST.PERFORM, a: 0, b: bytes.length, c: 0, d: 0, e: 0, f: 7 };
  return { f: { blob: bytes, str: () => "" }, r };
}

/** A page whose editor core answers `code` to `handed` (0: perform it), and what reached it, in order. */
function sinks(code = 0) {
  const log = [];
  let worker = {};
  const to = {
    log,
    core: (op, args) => { log.push(["core", op, ...args]); return Promise.resolve({ code }); },
    live: (op, args) => { log.push(["live", op, ...args]); return Promise.resolve(); },
    worker: () => worker,
    replace: () => { worker = {}; },
    say: (m) => log.push(["say", m]),
  };
  return to;
}

const answer = { status: 201, headers: [["content-type", "text/plain"]], body: Uint8Array.of(9) };

test("with no performer a fetch is left alone", async () => {
  const to = sinks();
  const { f, r } = frame();
  assert.equal(relayFromRun(f, r, to), true);
  await settle();
  assert.deepEqual(to.log, []);
});

test("the editor core remembers the request before the performer is called, and the answer goes back", async () => {
  const to = sinks();
  to.perform = async (tag, b) => { to.log.push(["perform", tag, [...b]]); return answer; };
  const { f, r } = frame();
  assert.equal(relayFromRun(f, r, to), true);
  await settle();
  assert.deepEqual(to.log, [
    ["core", "handed", bytes],
    ["perform", 7, [1, 2, 3]],
    ["live", "livefetched", 7, 201, '[["content-type","text/plain"]]', Uint8Array.of(9), ""],
  ]);
});

test("a request the editor core refused is not performed", async () => {
  const to = sinks(-2);
  to.perform = async () => { to.log.push(["perform"]); return answer; };
  const { f, r } = frame();
  relayFromRun(f, r, to);
  await settle();
  assert.deepEqual(to.log, [["core", "handed", bytes], ["live", "livefetched", 7, 0, "[]", new Uint8Array(0), "not_remembered"]]);
});

test("an answer for a run worker that is gone is dropped", async () => {
  const to = sinks();
  to.perform = async () => { to.replace(); return answer; };
  const { f, r } = frame();
  relayFromRun(f, r, to);
  await settle();
  assert.deepEqual(to.log, [["core", "handed", bytes]]);
});

test("a performer that fails, or says why, answers the request with the reason", async () => {
  for (const perform of [async () => { throw new Error("offline"); }, async () => ({ why: "offline" })]) {
    const to = sinks();
    to.perform = perform;
    const { f, r } = frame();
    relayFromRun(f, r, to);
    await settle();
    assert.deepEqual(to.log.at(-1), ["live", "livefetched", 7, 0, "[]", new Uint8Array(0), "offline"]);
  }
});

test("the core takes both calls: bytes that are nothing are refused, an answer for no fetch says nothing", async () => {
  const { instance } = await instantiateCore();
  const core = makeCore(instance.exports);
  assert.equal(core.run("handed", [Uint8Array.of(1)]).buf, -2);
  assert.equal(core.run("livefetched", [1, 200, "[]", new Uint8Array(0), ""]).buf, 0);
});
