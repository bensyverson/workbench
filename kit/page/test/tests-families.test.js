// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// runTests over port families, and the fix each test diagnostic carries. A rack (a port per channel) and a sender (an
// output per input it names) are the fixtures.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineRuntime } from "../../define/index.js";
import { rack, sender, bell } from "../../define/fixtures/families.js";
import { runTests } from "../index.js";

const pkg = (name, Grammar, runtime, tests, fn) => ({
  loaded: { name, content: "c", dialect: Grammar.dialect, grammar: Grammar, ui: null, runtime, examples: ["e.js"], refusals: [], tests: tests.map((t, i) => ({ name: `t${i}`, example: "e.js", inputs: [], expect: [], ...t })), foreign: [], data: {}, diagnostics: [] },
  options: { importModule: async () => ({ default: fn }) },
});
const go = (p) => runTests(p.loaded, p.options);

/** A rack that answers each cue with a peak on its channel, and fails when told to. */
const RACK = () => {
  const R = rack();
  const runtime = defineRuntime(R, {
    clock: () => ({ tick: 1 / 4 }), init: () => ({ t: 0, level: 0 }),
    step: (s, ctx) => {
      for (const [m, got] of Object.entries(ctx.inputs.cue)) for (const r of got) ctx.events.peak[m].push({ db: r.gain });
      return s;
    },
    events: { out: { peak: 4 }, in: { cue: 4 } },
  });
  return { R, runtime };
};
const kit = (tests) => { const { R, runtime } = RACK(); return pkg("rack", R, runtime, tests, () => R("d").channel("kick").channel("hat")); };

test("a test sends to a member of an input family and expects on a member of an Event output family", async () => {
  const r = await go(kit([{ inputs: [{ T: 0.5, in: "cue.kick", value: { gain: 3 } }], expect: [{ events: "peak.kick", records: [{ db: 3 }] }, { events: "peak.hat", count: 0 }] }]));
  assert.deepEqual(r.diagnostics, []);
});

test("a wrong expectation on a member is H006 naming it", async () => {
  const r = await go(kit([{ inputs: [{ T: 0.5, in: "cue.kick", value: {} }], expect: [{ events: "peak.kick", count: 2 }] }]));
  assert.deepEqual(r.diagnostics.map((d) => d.code), ["H006"]);
  assert.match(r.diagnostics[0].message, /peak\.kick/);
});

test("a member the example's Program does not have is H008, naming the ones it has", async () => {
  for (const t of [{ inputs: [{ T: 0.5, in: "cue.tom", value: {} }], expect: [{ events: "peak.kick", count: 0 }] }, { expect: [{ events: "peak.tom", count: 0 }] }]) {
    const r = await go(kit([t]));
    assert.deepEqual(r.diagnostics.map((d) => d.code), ["H008"]);
    assert.match(r.diagnostics[0].message, /tom.*kick/s);
  }
});

test("an events expectation reads a `to` member of an example that holds the Programs it names", async () => {
  const S = sender(), B = bell();
  const runtime = defineRuntime(S, {
    clock: () => ({ tick: 1 / 4 }), init: () => ({ t: 0, level: 0 }),
    step: (s, ctx) => { for (const m of Object.keys(ctx.events.send)) ctx.events.send[m].push({ pitch: 60 }); return s; },
    events: { out: { send: 1 } },
  });
  const fn = () => { const low = B("low"); return S("desk").instrument(low).route("one", low.in.ring); };
  const r = await go(pkg("sender", S, runtime, [{ until: 0.25, expect: [{ events: "send.low.ring", from: 0.25, count: 1 }] }], fn));
  assert.deepEqual(r.diagnostics, []);
});

test("every test diagnostic has a fix, and one of a test that could not run is about why", async () => {
  const failed = await go(kit([{ inputs: [], expect: [{ events: "peak.kick", count: 1 }] }, { expect: [{ diagnostic: "N004" }] }]));
  assert.deepEqual(failed.diagnostics.map((d) => d.code), ["H006", "H006"]);
  for (const d of failed.diagnostics) assert.match(d.fix, /correct the expectation/);

  const { R, runtime } = RACK();
  const broken = pkg("rack", R, runtime, [{ expect: [{ events: "peak.kick", count: 0 }] }], () => R("d").channel("kick").channel("kick"));
  const unbuilt = await go(broken);
  assert.deepEqual(unbuilt.diagnostics.map((d) => d.code), ["H008"]);
  assert.match(unbuilt.diagnostics[0].fix, /e\.js/);
  assert.match(unbuilt.diagnostics[0].fix, /rename it/, "the cause's own fix");
  assert.doesNotMatch(unbuilt.diagnostics[0].fix, /expectation/);

  const gone = pkg("rack", R, runtime, [{ expect: [{ events: "peak.kick", count: 0 }] }], null);
  const unimported = await runTests(gone.loaded, { importModule: async () => { throw new Error("no such file"); } });
  const threw = await go(pkg("rack", R, runtime, [{ expect: [{ events: "peak.kick", count: 0 }] }], () => { throw new Error("boom"); }));
  const member = await go(kit([{ expect: [{ events: "peak.tom", count: 0 }] }]));
  for (const r of [unimported, threw, member]) {
    const d = r.diagnostics[0];
    assert.equal(d.code, "H008");
    assert.equal(typeof d.fix, "string", d.message);
    assert.doesNotMatch(d.fix, /undefined/);
  }
});
