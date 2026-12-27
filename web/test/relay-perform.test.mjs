// web/relay.js carries a fetch to the page's performer (bench/HOST.md `[host.outcome]`): the editor core remembers it
// (`handed`) before the performer hears of it, and the answer goes back only to the run worker that asked. A question
// for a key goes to web/secrets.js the same way, and nothing of a key comes back.
import { test } from "node:test";
import assert from "node:assert/strict";
import { REQUEST, PERFORMER } from "../abi.js";
import { relayFromCore, relayFromRun } from "../relay.js";
import { makeCore } from "../host.js";
import { instantiateCore } from "./wasm.mjs";

const settle = () => new Promise((r) => setImmediate(r));
const bytes = Uint8Array.of(1, 2, 3);

const CALL = '{"method":"GET"}';

function frame() {
  const r = { kind: REQUEST.PERFORM, a: 0, b: bytes.length, c: bytes.length, d: CALL.length, e: PERFORMER.FETCH, f: 7 };
  return { f: { blob: bytes, str: () => CALL }, r };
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

const answer = { reply: { status: 201, headers: [["content-type", "text/plain"]] }, body: Uint8Array.of(9) };

test("with no performer a fetch is left alone", async () => {
  const to = sinks();
  const { f, r } = frame();
  assert.equal(relayFromRun(f, r, to), true);
  await settle();
  assert.deepEqual(to.log, []);
});

test("the editor core remembers the request before the performer is given the call, and the answer goes back", async () => {
  const to = sinks();
  to.perform = async (call) => { to.log.push(["perform", call]); return answer; };
  const { f, r } = frame();
  assert.equal(relayFromRun(f, r, to), true);
  await settle();
  assert.deepEqual(to.log, [
    ["core", "handed", bytes],
    ["perform", CALL],
    ["live", "livefetched", 7, '{"status":201,"headers":[["content-type","text/plain"]]}', Uint8Array.of(9)],
  ]);
});

test("a request the editor core refused is not performed, and is still answered", async () => {
  const to = sinks(-2);
  to.perform = async () => { to.log.push(["perform"]); return answer; };
  const { f, r } = frame();
  relayFromRun(f, r, to);
  await settle();
  assert.deepEqual(to.log, [["core", "handed", bytes], ["live", "livefetched", 7, '{"why":"not_remembered"}', new Uint8Array(0)]]);
});

test("a fetch is not sent for a run worker that went while it was being remembered", async () => {
  const to = sinks();
  to.core = (op, args) => { to.log.push(["core", op, ...args]); to.replace(); return Promise.resolve({ code: 0 }); };
  to.perform = async () => { to.log.push(["perform"]); return answer; };
  const { f, r } = frame();
  relayFromRun(f, r, to);
  await settle();
  assert.deepEqual(to.log, [["core", "handed", bytes]]);
});

test("an answer for a run worker that is gone is dropped", async () => {
  const to = sinks();
  to.perform = async () => { to.replace(); return answer; };
  const { f, r } = frame();
  relayFromRun(f, r, to);
  await settle();
  assert.deepEqual(to.log, [["core", "handed", bytes]]);
});

test("a performer that breaks answers the request with nothing the core takes for a fact", async () => {
  const to = sinks();
  to.perform = async () => { throw new Error("broke"); };
  const { f, r } = frame();
  relayFromRun(f, r, to);
  await settle();
  assert.deepEqual(to.log.at(-1), ["live", "livefetched", 7, "null", new Uint8Array(0)]);
});

const question = () => ({
  f: { blob: bytes, str: (a) => (a === 0 ? "app.bench" : "https://a.example a_key") },
  r: { kind: REQUEST.ASK_KEY, a: 0, b: 9, c: 9, d: 23, e: 0, f: 5 },
});

test("a question for a key names the file, origin and secret, and only whether one is held goes back", async () => {
  for (const [held, word] of [[true, 1], [false, 0]]) {
    const to = sinks();
    to.key = async (ask) => { to.log.push(["key", ask]); return held; };
    const { f, r } = question();
    assert.equal(relayFromRun(f, r, to), true);
    await settle();
    assert.deepEqual(to.log, [["key", { file: "app.bench", origin: "https://a.example", secret: "a_key" }], ["live", "livekeyed", 5, word]]);
  }
});

test("a page that holds no keys, or whose dialog breaks, answers that it holds none", async () => {
  for (const key of [undefined, async () => { throw new Error("broke"); }]) {
    const to = sinks();
    to.key = key;
    const { f, r } = question();
    relayFromRun(f, r, to);
    await settle();
    assert.deepEqual(to.log, [["live", "livekeyed", 5, 0]]);
  }
});

test("a key's answer for a run worker that is gone is dropped", async () => {
  const to = sinks();
  to.key = async () => { to.replace(); return true; };
  const { f, r } = question();
  relayFromRun(f, r, to);
  await settle();
  assert.deepEqual(to.log, []);
});

test("the core saying a person opened a file has the page forget the keys of its name", () => {
  const to = sinks();
  to.forgetKeys = (file) => to.log.push(["forget", file]);
  const f = { blob: bytes, str: () => "a.bench" };
  assert.equal(relayFromCore(f, { kind: REQUEST.FORGET_KEYS, a: 0, b: 7, c: 0, d: 0, e: 0, f: 0 }, to), true);
  assert.deepEqual(to.log, [["forget", "a.bench"]]);
});

test("the run worker's Open is carried to the core, which says what to forget", () => {
  const to = sinks();
  to.forgetKeys = (file) => to.log.push(["forget", file]);
  const f = { blob: bytes, str: (a) => (a === 0 ? "lib" : "a.bench") };
  assert.equal(relayFromRun(f, { kind: REQUEST.OPEN, a: 0, b: 3, c: 3, d: 7, e: 1, f: 0 }, to), true);
  assert.deepEqual(to.log, [["core", "openfile", "lib", "a.bench", 1]]);
});

test("the core takes the calls: bytes that are nothing are refused, an answer for no request says nothing", async () => {
  const { instance } = await instantiateCore();
  const core = makeCore(instance.exports);
  assert.equal(core.run("handed", [Uint8Array.of(1)]).buf, -2);
  assert.equal(core.run("livefetched", [1, '{"status":200,"headers":[]}', new Uint8Array(0)]).buf, 0);
  assert.equal(core.run("livekeyed", [1, 1]).buf, 0);
});
