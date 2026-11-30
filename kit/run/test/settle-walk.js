// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// Shared by test/settle-walk.test.js and prerelease/settle-walk.prerelease.js (no test here): a seeded walk of
// param-judge-walk's greenhouse that asks run.refusal after every call, with each at-once edit's call made next on the
// same run. Checked: a question changes nothing; the call answers what the question did; a call that returns applied
// its edit (the run was not made from a log); a refused call changes nothing; and after every call, a step included,
// the log replays to the same hashes, build events, notes, params and state.
import assert from "node:assert/strict";
import { createRun, RunError, replay } from "../index.js";
import { cmp, parseQ, qText, toNumber } from "../../define/rational.js";
import { toQ } from "../seconds.js";
import { greenhouse } from "./param-judge-walk.js";

const PARTS = ["sensor", "vent"];
const BORES = [1, 2, 3, 4, 5, 6, 6.5, 7, 8];

/** A small seeded stream (mulberry32), so a failing case is named by its seed. @param {number} seed */
function stream(seed) {
  let a = seed >>> 0;
  const next = () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  return { next, pick: (list) => list[Math.floor(next() * list.length)] };
}

const seen = (run) => JSON.stringify({
  record: run.record(), jumps: run.jumps, revision: run.revision, key: run.compositionKey, next: run.nextInstant(),
  diagnostics: run.diagnostics, builds: run.builds, checkpoints: run.checkpoints.length, stats: run.stats(),
  parts: PARTS.map((p) => [run.state(p), run.params(p), run.key(p), run.snapshot(p)]),
});

function replays(g, live, where) {
  if (!live.hashes.length) return;
  const r = replay(g.composed, g.options, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, `${where}: ${JSON.stringify(r.diagnostics)}`);
  assert.deepEqual(r.run.diagnostics, live.diagnostics, `${where}: the replay's notes`);
  for (const p of PARTS) {
    assert.deepEqual(r.run.params(p), live.params(p), `${where}: the replay's params of ${p}`);
    assert.deepEqual(r.run.state(p), live.state(p), `${where}: the replay's state of ${p}`);
  }
}

/**
 * One seeded walk of `steps` calls. @param {"tick" | "frame" | "alone"} clock @param {number} seed @param {number} steps
 * @returns {{ questions: number, behind: number, refused: number, taken: number }}  `behind`: questions asked with an
 * input logged ahead of the run's T
 */
export function settleWalk(clock, seed, steps) {
  const g = greenhouse(clock);
  const rnd = stream(seed);
  const live = createRun(g.composed, g.options);
  const counts = { questions: 0, behind: 0, refused: 0, taken: 0 };
  const edit = (value) => ({ kind: "param", part: "vent", name: "bore", value });
  const ask = (value, where) => {
    const before = seen(live);
    const said = live.refusal(edit(value));
    assert.equal(seen(live), before, `${where}: the question about ${value} changed the run`);
    counts.questions++;
    if (live.log.inputs.some((e) => cmp(parseQ(e.T), live.T) > 0)) counts.behind++;
    return said;
  };
  for (let k = 0; k < steps; k++) {
    const where = `${clock} seed ${seed} call ${k}`;
    const op = rnd.pick(["run", "run", "step", "step", "editNow", "editNow", "editNow", "editAt", "gainNow", "gainAt", "gainAt", "in", "rebuild", "frame", "rewind"]);
    const now = toNumber(live.T);
    // half the stamps ahead fall inside the at-once millisecond, where they wait in front of the next question
    const ahead = () => Math.round((now + rnd.pick([0.0004, 0.001, 0.001, 0.001, 0.004, 0.05, 0.13])) * 10000) / 10000;
    const after = (T) => { const l = live.hashes.length ? parseQ(live.hashes.at(-1).T) : null; return !l || cmp(toQ(T), l) > 0; };
    // an input stamped before one already applied is refused with a plain Error: not what this walk is about
    const log = (e) => { try { live.input(e); } catch (x) { if (!(x instanceof RunError) && !/^an input stamped/.test(x.message)) throw x; } };
    if (op === "run") live.runUntil(Math.round((now + rnd.pick([0.003, 0.017, 0.05, 0.1, 0.23])) * 1000) / 1000);
    else if (op === "step") live.step();
    else if (op === "editNow") {
      const value = rnd.pick(BORES);
      const said = ask(value, where);
      const before = seen(live), noted = live.diagnostics.length;
      const waiting = live.log.inputs;
      let thrown = null, sent = null;
      try { sent = live.inputNow(edit(value)); } catch (x) { if (!(x instanceof RunError)) throw x; thrown = x; }
      assert.equal(thrown?.message ?? null, said?.message ?? null, `${where}: run.refusal and the call agree about ${value}`);
      if (thrown) { counts.refused++; assert.equal(seen(live), before, `${where}: the refused call changed the run`); }
      else {
        counts.taken++;
        // the call applies what waited too, and notes of those are theirs: this edit's own names its stamp and value
        const T = qText(sent.T);
        const own = live.diagnostics.slice(noted).filter((d) => d.param === "bore" && d.T === T && d.message.includes(`with ${value}:`));
        if (!waiting.some((e) => e.name === "bore" && e.value === value && e.T === T)) assert.deepEqual(own, [], `${where}: logged and then not applied`);
        assert.deepEqual([live.params("vent").bore, live.state("vent").built], [value, value * 10], `${where}: applied, so built`);
      }
    } else if (op === "editAt") { const T = ahead(); if (after(T)) log({ ...edit(rnd.pick([1, 2, 3, 5])), T }); }
    else if (op === "gainNow") live.inputNow({ kind: "param", part: "vent", name: "gain", value: rnd.pick([0, 1, 2, 3]) });
    else if (op === "gainAt") { const T = ahead(); if (after(T)) log({ kind: "param", part: "vent", name: "gain", value: rnd.pick([0, 1, 2, 3]), T }); }
    else if (op === "in") { const T = ahead(); if (after(T)) log({ kind: "in", part: "vent", name: "e", value: { n: k }, T }); }
    else if (op === "rebuild") { const T = ahead(); if (after(T)) log({ kind: "rebuild", part: "vent", record: rnd.pick([g.wider, g.composed.parts.find((p) => p.name === "vent").record]), T }); }
    else if (op === "frame") { const T = ahead(); if (clock === "frame" && after(T) && cmp(toQ(T), live.T) > 0) log({ kind: "frame", T, ...(rnd.next() < 0.5 ? { capped: { wall: 0.5, kept: 0.1 } } : {}) }); }
    else if (op === "rewind" && now > 0) live.rewind(Math.round(now * rnd.next() * 1000) / 1000);
    ask(rnd.pick(BORES), where);
    replays(g, live, where);
  }
  return counts;
}
