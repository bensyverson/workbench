// web/relay.js carries an ask to web/model.js (bench/HOST.md `[host.outcome]`): the editor core remembers it (`handed`)
// before `sample` hears of it, and what `sample` said goes back only to the run worker that asked.
import { test } from "node:test";
import assert from "node:assert/strict";
import { REQUEST, PERFORMER } from "../abi.js";
import { relayFromRun } from "../relay.js";

const settle = () => new Promise((r) => setImmediate(r));
const bytes = Uint8Array.of(1, 2, 3);
const CALL = '{"input":[]}';

const frame = () => ({
  f: { blob: bytes, str: () => CALL },
  r: { kind: REQUEST.PERFORM, a: 0, b: bytes.length, c: bytes.length, d: CALL.length, e: PERFORMER.ASK, f: 7 },
});

function sinks(code = 0) {
  const log = [];
  let worker = {};
  let hold;
  const to = {
    log,
    core: (op, args) => { log.push(["core", op, ...args]); return to.held ? new Promise((r) => { hold = r; }) : Promise.resolve({ code }); },
    release: () => hold({ code }),
    live: (op, args) => { log.push(["live", op, ...args]); return Promise.resolve(); },
    worker: () => worker,
    replace: () => { worker = {}; },
    say: () => {},
    ask: async (call) => { log.push(["ask", call]); return "reply"; },
    perform: async () => { log.push(["perform"]); return {}; },
  };
  return to;
}

const go = async (to) => {
  const { f, r } = frame();
  assert.equal(relayFromRun(f, r, to), true);
  await settle();
};

test("the editor core remembers the ask before sample is called, and the reply goes back under its tag", async () => {
  const to = sinks();
  await go(to);
  assert.deepEqual(to.log, [["core", "handed", bytes], ["ask", CALL], ["live", "liveperformed", 7, "reply"]]);
});

test("nothing is asked until the editor core has answered", async () => {
  const to = sinks();
  to.held = true;
  await go(to);
  assert.deepEqual(to.log, [["core", "handed", bytes]]);
  to.release();
  await settle();
  assert.deepEqual(to.log.map((l) => l[0]), ["core", "ask", "live"]);
});

test("an ask the editor core refused, or failed on, is not asked and is still answered", async () => {
  const failing = sinks();
  failing.core = (op, args) => { failing.log.push(["core", op, ...args]); return Promise.reject(new Error("gone")); };
  for (const to of [sinks(-2), failing]) {
    await go(to);
    assert.deepEqual(to.log, [["core", "handed", bytes], ["live", "liveperformed", 7, '{"error":{"code":"not_remembered"}}']]);
  }
});

test("a run worker gone before sample is called is asked nothing for", async () => {
  const to = sinks();
  to.held = true;
  await go(to);
  to.replace();
  to.release();
  await settle();
  assert.deepEqual(to.log, [["core", "handed", bytes]]);
});

test("a reply for a run worker that is gone is dropped", async () => {
  const to = sinks();
  to.ask = async () => { to.replace(); return "reply"; };
  await go(to);
  assert.deepEqual(to.log, [["core", "handed", bytes]]);
});

test("an ask that throws still answers", async () => {
  const to = sinks();
  to.ask = () => Promise.reject(new Error("boom"));
  await go(to);
  assert.deepEqual(to.log.at(-1), ["live", "liveperformed", 7, ""]);
});
