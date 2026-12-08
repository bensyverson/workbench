// web/coalesce.js: while a call is in flight, a newer preview (a slider's input, a drag's pointer move) for the same node
// replaces the waiting one, so a slow core is not handed every step of a gesture to replay after the release.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCoalescer, createQueues } from "../coalesce.js";
import { EVENT } from "../abi.js";

/** A coalescer whose calls are held until `release()`, and the labels they ran in order. */
function rig() {
  const ran = [];
  const gates = [];
  const c = createCoalescer();
  /** @param {number} node @param {number} kind @param {string} label */
  const send = (node, kind, label, replaces = kind === EVENT.INPUT || kind === EVENT.POINTER_MOVE) =>
    c.submit({ node, kind, replaces, run: () => { ran.push(label); return new Promise((r) => gates.push(r)); } });
  const release = async () => { gates.shift()?.(); await new Promise((r) => setImmediate(r)); };
  return { ran, send, release, c };
}

const IN = EVENT.INPUT;
const CH = EVENT.CHANGE_VALUE;

test("queued previews for one node collapse to the latest; the one in flight is untouched", async () => {
  const { ran, send, release } = rig();
  send(1, IN, "a");
  send(1, IN, "b");
  send(1, IN, "c");
  send(1, IN, "d");
  assert.deepEqual(ran, ["a"]);
  await release();
  assert.deepEqual(ran, ["a", "d"], "b and c were replaced by d");
  await release();
  assert.deepEqual(ran, ["a", "d"]);
});

test("a commit is kept and supersedes the node's waiting previews", async () => {
  const { ran, send, release } = rig();
  send(1, IN, "p0");
  send(1, IN, "p1");
  send(1, IN, "p2");
  send(1, CH, "commit");
  await release();
  assert.deepEqual(ran, ["p0", "commit"]);
  await release();
});

test("two commits are both kept", async () => {
  const { ran, send, release } = rig();
  send(1, CH, "c0");
  send(1, CH, "c1");
  send(1, EVENT.POINTER_DOWN, "down");
  await release();
  await release();
  await release();
  assert.deepEqual(ran, ["c0", "c1", "down"]);
});

test("order between different nodes, and between previews and commits, is strict: the newest preview runs last", async () => {
  const { ran, send, release } = rig();
  send(9, EVENT.CLICK, "first");
  send(1, IN, "a1");
  send(2, IN, "b1");
  send(1, IN, "a2");
  send(2, IN, "b2");
  send(3, CH, "other commit");
  send(1, IN, "a3");
  for (let i = 0; i < 8; i++) await release();
  assert.deepEqual(ran, ["first", "b2", "other commit", "a3"], "a newer preview drops the older waiting one and goes to the end, so calls run in the order they were made");
});

test("a preview after a waiting commit for the same node is its own entry, behind the commit", async () => {
  const { ran, send, release } = rig();
  send(5, CH, "busy");
  send(1, CH, "commit");
  send(1, IN, "after");
  for (let i = 0; i < 4; i++) await release();
  assert.deepEqual(ran, ["busy", "commit", "after"]);
});

test("a drag's pointer moves collapse; its down and up are never dropped", async () => {
  const { ran, send, release } = rig();
  const M = EVENT.POINTER_MOVE;
  send(7, EVENT.POINTER_DOWN, "down");
  send(7, M, "m1");
  send(7, M, "m2");
  send(7, M, "m3");
  send(7, EVENT.POINTER_UP, "up");
  for (let i = 0; i < 6; i++) await release();
  assert.deepEqual(ran, ["down", "m3", "up"]);
});

test("an input and a pointer move on one node do not replace each other", async () => {
  const { ran, send, release } = rig();
  send(1, CH, "busy");
  send(1, IN, "in");
  send(1, EVENT.POINTER_MOVE, "move");
  for (let i = 0; i < 4; i++) await release();
  assert.deepEqual(ran, ["busy", "in", "move"]);
});

test("a call that fails does not stop the queue", async () => {
  const c = createCoalescer();
  const ran = [];
  c.submit({ node: 1, kind: CH, run: () => Promise.reject(new Error("boom")) });
  c.submit({ node: 2, kind: CH, run: async () => { ran.push("next"); } });
  await new Promise((r) => setImmediate(r));
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(ran, ["next"]);
});

test("a pointer move that does not replace (a stroke, a held button) is passed through untouched", async () => {
  const { ran, send, release } = rig();
  send(4, EVENT.POINTER_DOWN, "down");
  for (const l of ["s1", "s2", "s3"]) send(4, EVENT.POINTER_MOVE, l, false);
  send(4, EVENT.POINTER_UP, "up");
  for (let i = 0; i < 6; i++) await release();
  assert.deepEqual(ran, ["down", "s1", "s2", "s3", "up"]);
});

test("a key sequence and a hold's down and up are passed through untouched", async () => {
  const { ran, send, release } = rig();
  send(-1, EVENT.KEY_DOWN, "k1");
  send(-1, EVENT.KEY_DOWN, "k2");
  send(-1, EVENT.KEY_UP, "k3");
  send(6, EVENT.POINTER_DOWN, "hold");
  send(6, EVENT.POINTER_UP, "release");
  send(6, EVENT.POINTER_DOWN, "hold again");
  send(8, EVENT.GAMEPAD, "pad1");
  send(8, EVENT.GAMEPAD, "pad2");
  for (let i = 0; i < 10; i++) await release();
  assert.deepEqual(ran, ["k1", "k2", "k3", "hold", "release", "hold again", "pad1", "pad2"]);
});

test("the editor core's queue and the run worker's are separate: a chrome event is not held behind an in-flight live call", async () => {
  const { core, run } = createQueues();
  const ran = [];
  const gates = [];
  run.submit({ node: 1, kind: EVENT.INPUT, replaces: true, run: () => { ran.push("live preview"); return new Promise((r) => gates.push(r)); } });
  core.submit({ node: 2, kind: EVENT.CLICK, run: async () => { ran.push("chrome click"); } });
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(ran, ["live preview", "chrome click"], "the click ran while the preview was still out");
  gates[0]();
});

test("a resize replaces the one waiting for its node, and not another node's", async () => {
  const { ran, send, release } = rig();
  send(1, EVENT.CLICK, "busy");
  send(5, EVENT.RESIZE, "r1", true);
  send(6, EVENT.RESIZE, "other", true);
  send(5, EVENT.RESIZE, "r2", true);
  for (let i = 0; i < 4; i++) await release();
  assert.deepEqual(ran, ["busy", "other", "r2"]);
});
