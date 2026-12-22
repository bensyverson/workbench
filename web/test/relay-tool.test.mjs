// web/relay.js carries a tool call and a listing to web/tools.js (bench/HOST.md `[host.invoke]`): the editor core
// remembers a call (`handed`) before `callTool` hears of it, and what was said goes back only to the worker that asked.
import { test } from "node:test";
import assert from "node:assert/strict";
import { REQUEST, PERFORMER } from "../abi.js";
import { relayFromRun } from "../relay.js";

const settle = () => new Promise((r) => setImmediate(r));
const bytes = Uint8Array.of(1, 2, 3);
const CALL = '{"server":"Desk","tool":"send","input":"{}"}';

const perform = () => ({
  f: { blob: bytes, str: () => CALL },
  r: { kind: REQUEST.PERFORM, a: 0, b: bytes.length, c: bytes.length, d: CALL.length, e: PERFORMER.TOOL, f: 7 },
});
const listing = () => ({ f: { blob: bytes, str: () => "Desk" }, r: { kind: REQUEST.LIST_TOOLS, a: 0, b: 4, c: 0, d: 0, e: 0, f: 9 } });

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
    ask: async () => { log.push(["ask"]); return "asked"; },
    perform: async () => { log.push(["fetch"]); return {}; },
    tool: async (call) => { log.push(["tool", call]); return "reply"; },
    list: async (server) => { log.push(["list", server]); return "listed"; },
  };
  return to;
}

const go = async (to, of = perform) => {
  const { f, r } = of();
  assert.equal(relayFromRun(f, r, to), true);
  await settle();
};

test("the editor core remembers a tool call before the tool hears of it, and the reply goes back under its tag", async () => {
  const to = sinks();
  await go(to);
  assert.deepEqual(to.log, [["core", "handed", bytes], ["tool", CALL], ["live", "liveperformed", 7, "reply"]]);
});

test("a call the editor core did not take is not made and is still answered", async () => {
  const failing = sinks();
  failing.core = (op, args) => { failing.log.push(["core", op, ...args]); return Promise.reject(new Error("gone")); };
  for (const to of [sinks(-2), failing]) {
    await go(to);
    assert.deepEqual(to.log, [["core", "handed", bytes], ["live", "liveperformed", 7, '{"error":{"code":"not_remembered"}}']]);
  }
});

test("a run worker gone by the time the call is remembered calls nothing", async () => {
  const to = sinks();
  to.held = true;
  await go(to);
  assert.deepEqual(to.log, [["core", "handed", bytes]]);
  to.replace();
  to.release();
  await settle();
  assert.deepEqual(to.log, [["core", "handed", bytes]]);
});

test("a call that throws still has an outcome, and a reply for a gone worker is dropped", async () => {
  const thrown = sinks();
  thrown.tool = () => Promise.reject(new Error("boom"));
  await go(thrown);
  assert.deepEqual(thrown.log.at(-1), ["live", "liveperformed", 7, ""]);
  const gone = sinks();
  gone.tool = async () => { gone.replace(); return "reply"; };
  await go(gone);
  assert.deepEqual(gone.log, [["core", "handed", bytes]]);
});

test("a listing is asked and answered under its tag, and is not remembered", async () => {
  const to = sinks();
  await go(to, listing);
  assert.deepEqual(to.log, [["list", "Desk"], ["live", "livelisted", 9, "listed"]]);
});

test("a listing always has an answer, save for a worker that is gone", async () => {
  const thrown = sinks();
  thrown.list = () => Promise.reject(new Error("boom"));
  await go(thrown, listing);
  assert.deepEqual(thrown.log, [["live", "livelisted", 9, ""]]);
  const none = sinks();
  delete none.list;
  await go(none, listing);
  assert.deepEqual(none.log, [["live", "livelisted", 9, '{"missing":"mcp"}']]);
  const gone = sinks();
  gone.list = async () => { gone.replace(); return "listed"; };
  await go(gone, listing);
  assert.deepEqual(gone.log, []);
});
