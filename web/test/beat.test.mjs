// The heartbeat (leaf UMQGmf and its design doc): the core calls its `beat` import every
// `BEAT_STEPS` steps of any run, the page's imports provide it, and the worker turns it into at most one word to the page
// a `BEAT_MS`, so the runner's watchdog can tell a long healthy run from a hang.
import { test } from "node:test";
import assert from "node:assert/strict";
import { instantiateCore } from "./wasm.mjs";
import { docArgs } from "./docArgs.mjs";
import { coreImports } from "../compiled.js";
import { BEAT_MS, makeBeat, makeCore } from "../host.js";
import { REQUEST, readFrame } from "../abi.js";
import { requestsOf } from "../dom.js";


/** The beats the run worker's instance made taking the settled job for `text`. */
async function beatsOfJob(name, text) {
  const editor = makeCore((await instantiateCore()).instance.exports);
  const { instance, counters } = await instantiateCore();
  const runner = makeCore(instance.exports);
  editor.run("init", []);
  editor.run("loadTexts", docArgs(name, text, 0));
  const f = readFrame(editor.run("tick", [400]).buf);
  const r = requestsOf(f).find((q) => q.kind === REQUEST.RUN);
  assert.ok(r, "the editor core asks for a run");
  const before = counters.beat;
  runner.run("runjob", [f.blob.slice(r.a, r.a + r.b)]);
  return { beats: counters.beat - before, counters };
}

test("the real core beats in compiled code: a function's loop past four beat periods beats four times", async () => {
  const text = "bench 1\nfn main() -> int {\n  var i = 0\n  while i < 300000 { i += 1 }\n  return i\n}\n";
  const { beats, counters } = await beatsOfJob("spin.bench", text);
  assert.ok(counters.call > 0, "the function ran compiled");
  assert.ok(beats >= 4, `300,000 loop passes are more than four beat periods: ${beats} beats`);
});

/** A Spin Program whose `init` loops `p.k` times before it returns, with `extra` lines in its file and `init`'s state. */
const spin = (records, field) => `bench 1
use "view" { Node, View, el, text }
pub builder Spin { k: int in 0...1000000 = 300000 }
${records}
pub language Spin {
  fn clock(p: Spin) -> Clock { return .demand }
  fn init(p: Spin) -> State {
    var i = 0
    while i < p.k { i += 1 }
    return State(s: i${field})
  }
}
pub let spin = Spin()
pub ui Spin {
  /// Count
  /// The passes init made.
  fn count(st: State, p: Spin, v: View) -> Node { return el(.div, .(), [text("{st.s}")]) }
}
`;

// A Program's live run plays its hooks on the run worker's compiled engine (leaf vQIVVL), so its init beats from
// compiled code; one the compiler refuses falls back to the interpreter, whose loop beats too.
test("the real core beats in a Program's live run: its init, run compiled as its views open, beats", async () => {
  const { beats, counters } = await beatsOfJob("spin.bench", spin("record State { s: int }", ""));
  assert.ok(counters.call > 0, "the live views' hooks ran compiled");
  assert.ok(beats >= 4, `300,000 loop passes are more than four beat periods: ${beats} beats`);
});

test("the real core beats in the interpreter: a Program the compiler refuses falls back, and its init beats", async () => {
  // `==` on a Param is a form the compiler refuses (bench-wasm-check's `refused` scenario)
  const records = `record Cfg { speed: Param<f64> }
let boost = param(1.0, in: 0.0...10.0)
let cfg: Cfg = Cfg(speed: boost)
record State { s: int, same: bool }`;
  const { beats, counters } = await beatsOfJob("spin.bench", spin(records, ", same: cfg.speed == boost"));
  assert.equal(counters.call, 0, "nothing ran compiled: the run fell back to the interpreter");
  assert.ok(beats >= 4, `300,000 loop passes are more than four beat periods: ${beats} beats`);
});

test("coreImports provides beat, calling the hook it was given, and a beat with no hook does nothing", () => {
  let n = 0;
  coreImports(() => null, () => { n++; }).env.beat();
  assert.equal(n, 1);
  coreImports(() => null).env.beat();
});

test("the worker's beat posts at most once a BEAT_MS, the first at once", () => {
  let t = 1000;
  /** @type {any[]} */
  const posted = [];
  const beat = makeBeat((m) => posted.push(m), () => t);
  beat();
  assert.deepEqual(posted, [{ beat: true }], "the first beat is posted");
  t += BEAT_MS - 1;
  beat();
  beat();
  assert.equal(posted.length, 1, "beats inside the interval are dropped");
  t += 1;
  beat();
  assert.equal(posted.length, 2, "one a BEAT_MS");
  assert.ok(BEAT_MS >= 100 && BEAT_MS <= 1000, "a few a second");
});
