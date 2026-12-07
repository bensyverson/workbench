// The run worker's session over the built wasm (leaf uE2G9V): the editor core and a second instance (the run worker) as
// the page runs them, on an FM-shaped tick Program with a view (fixtures/synth.bench). The run is kept across settles
// and driven by display frames; when the page's watchdog replaces the worker, the editor core's recovery job replays the
// log it kept on a fresh instance, in slices.
import { test } from "node:test";
import { docArgs } from "./docArgs.mjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { instantiateCore } from "./wasm.mjs";
import { OP, PATCH_ARGS, REQUEST, readFrame } from "../abi.js";
import { requestsOf } from "../dom.js";
import { makeCore } from "../host.js";

const DOC = readFileSync(fileURLToPath(new URL("./fixtures/synth.bench", import.meta.url)), "utf8");
const send = (core, op, ...args) => core.run(op, args).buf;

/** The last block count and ratio a frame's text shows, or null. */
function meter(frame) {
  const all = [...new TextDecoder().decode(frame.blob).matchAll(/block (\d+) ratio ([\d.]+)/g)];
  return all.length ? { n: Number(all[all.length - 1][1]), ratio: all[all.length - 1][2] } : null;
}

/** The op of each patch in a frame, in order. */
function ops(frame) {
  const out = [];
  const p = frame.patches;
  for (let i = 0; i < p.length; i += 1 + PATCH_ARGS[p[i] - 1]) out.push(p[i]);
  return out;
}

/** Hands a run-worker frame's `LOG` tails to the editor core, as the page's relay does. */
function relay(editor, frame) {
  for (const r of requestsOf(frame)) if (r.kind === REQUEST.LOG) send(editor, "logtail", frame.blob.slice(r.a, r.a + r.b));
}

/** The `RUN` request in an editor-core frame. */
function runOf(frame) {
  const r = requestsOf(frame).find((q) => q.kind === REQUEST.RUN);
  return r && frame.blob.slice(r.a, r.a + r.b);
}

/** Both instances, the synth settled, run and shown; `last` follows the meter the page was last shown. */
async function opened() {
  const editor = makeCore((await instantiateCore()).instance.exports);
  const runner = makeCore((await instantiateCore()).instance.exports);
  send(editor, "init");
  send(editor, "loadTexts", ...docArgs("synth.bench", DOC, 0));
  const report = send(runner, "runjob", runOf(readFrame(send(editor, "tick", 400))));
  assert.ok(readFrame(send(editor, "report", report)), "the report is current");
  const shown = readFrame(send(runner, "liveshow", 0));
  relay(editor, shown);
  const s = { editor, runner, shown, last: meter(shown), wall: 1000 };
  return s;
}

/** `n` display frames of 1/60 s on the run worker, their tails relayed. */
function play(s, n) {
  for (let i = 0; i < n; i++) {
    s.wall += 1000 / 60;
    const buf = send(s.runner, "liveframe", s.wall);
    if (!buf) continue;
    const f = readFrame(buf);
    relay(s.editor, f);
    s.last = meter(f) ?? s.last;
  }
}

test("a clocked run asks for display frames, and they drive it", async () => {
  const s = await opened();
  assert.ok(requestsOf(s.shown).some((r) => r.kind === REQUEST.FRAMES && r.a === 1), "FRAMES on");
  assert.equal(s.last.n, 0);
  assert.ok(ops(s.shown).includes(OP.CLEAR), "a new run's section is drawn afresh");
  play(s, 61);
  assert.ok(s.last.n >= 7, `a second of frames steps the 1/8 s tick: ${s.last.n}`);
});

test("an edit taken in place keeps the run: the same instance takes the job, and its views are patched, not drawn afresh", async () => {
  const s = await opened();
  play(s, 61);
  const at = DOC.indexOf("2.0");
  send(s.editor, "edit", at, at + 3, "3.0", 2000);
  const report = send(s.runner, "runjob", runOf(readFrame(send(s.editor, "tick", 2500))));
  assert.ok(readFrame(send(s.editor, "report", report)), "the report is current");
  const shown = readFrame(send(s.runner, "liveshow", 0));
  assert.equal(ops(shown).filter((o) => o === OP.CLEAR).length, 0, "no fresh section");
  assert.equal(meter(shown)?.ratio, "3.00", "the edit is in force");
  play(s, 30);
  assert.ok(s.last.n >= 1, "the run plays on");
});

test("a watchdog's loss is recovered: the editor core's recovery job replays the kept log on a fresh instance, in slices", async () => {
  const s = await opened();
  play(s, 61);
  const at = DOC.indexOf("2.0");
  send(s.editor, "edit", at, at + 3, "3.0", 2000);
  send(s.editor, "report", send(s.runner, "runjob", runOf(readFrame(send(s.editor, "tick", 2500)))));
  relay(s.editor, readFrame(send(s.runner, "liveshow", 0)));
  play(s, 90);
  const was = s.last;

  // the page's watchdog terminated the run worker: the editor core answers `run_lost` with a recovery job
  const job = runOf(readFrame(send(s.editor, "runlost")));
  assert.ok(job, "a recovery job");
  const fresh = makeCore((await instantiateCore()).instance.exports);
  const report = send(fresh, "runjob", job);
  assert.ok(readFrame(send(s.editor, "report", report)), "the recovery's report is current");
  let f = readFrame(send(fresh, "liveshow", 0));
  let last = meter(f);
  let slices = 0;
  while (requestsOf(f).some((r) => r.kind === REQUEST.MORE)) {
    f = readFrame(send(fresh, "livecontinue"));
    last = meter(f) ?? last;
    assert.ok(++slices < 100, "the replay ends");
  }
  assert.ok(slices >= 2, `a long log replays in more than one slice: ${slices}`);
  assert.deepEqual(last, was, "the fresh worker shows the moment the lost one was at");
});
