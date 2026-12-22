// web/model.js calls the artifact's `sample` with the call the core made and hands back what it said (bench/HOST.md
// `[host.ask]`). It decides nothing: the core reads the reply. No model is called.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createModel } from "../model.js";
import { USE_MS } from "../claude-use.js";

const input = [{ role: "user", content: "hi" }];
const options = { modelTier: "quick", cache: { gcTime: 3600000, refresh: true } };
const call = (extra = {}) => JSON.stringify({ input, options, requires: [], ...extra });

/** A host whose `use("sample")` gives `sample`, and what it was asked for. */
function host(sample) {
  const asked = [];
  const claude = { use: async (name) => { asked.push(name); return sample; } };
  return { claude, asked };
}

/** A `sample` that records its calls and answers with `answer`. */
function sampling(answer, limits) {
  const calls = [];
  const sample = async (...args) => { calls.push(args); return answer(); };
  if (limits) sample.limits = limits;
  return { sample, calls };
}

const perform = async (claude, c = call(), deps = {}) => JSON.parse(await createModel({ claude: () => claude, ...deps }).perform(c));

test("sample is given the core's turns and options and nothing else, and its result goes back", async () => {
  const s = sampling(() => ({ text: "yo", truncated: false, modelTierApplied: "quick" }));
  const h = host(s.sample);
  const said = await perform(h.claude);
  assert.deepEqual(h.asked, ["sample"]);
  assert.deepEqual(s.calls, [[input, options]]);
  assert.deepEqual(said, { result: { text: "yo", truncated: false, modelTierApplied: "quick" } });
});

test("a rejection goes back with its code", async () => {
  const s = sampling(() => Promise.reject({ code: "rate_limited", message: "slow", text: "part" }));
  assert.deepEqual(await perform(host(s.sample).claude), { error: { code: "rate_limited", message: "slow" } });
  const bare = sampling(() => Promise.reject("nope"));
  assert.ok("error" in await perform(host(bare.sample).claude));
});

test("no host, a null sample or a use that rejects says sample is missing", async () => {
  const rejects = { use: () => Promise.reject(new Error("no")) };
  for (const claude of [undefined, {}, host(null).claude, rejects]) {
    assert.deepEqual(await perform(claude), { missing: "sample" });
  }
});

test("a use that never answers is missing after the wait, and the next ask hears a late answer", async () => {
  let give;
  const claude = { use: () => new Promise((r) => { give = r; }) };
  const timers = [];
  const model = createModel({ claude: () => claude, setTimer: (fn, ms) => (timers.push({ fn, ms }), timers.length), clearTimer: () => {} });
  const first = model.perform(call());
  await new Promise((r) => setImmediate(r));
  assert.equal(timers[0].ms, USE_MS);
  timers[0].fn();
  assert.deepEqual(JSON.parse(await first), { missing: "sample" });
  const s = sampling(() => ({ text: "late" }));
  give(s.sample);
  assert.deepEqual(JSON.parse(await model.perform(call())), { result: { text: "late" } });
});

test("the call itself has no timeout", async () => {
  let done;
  const s = sampling(() => new Promise((r) => { done = r; }));
  const timers = [];
  const model = createModel({ claude: () => host(s.sample).claude, setTimer: (fn) => (timers.push(fn), timers.length), clearTimer: () => {} });
  const answer = model.perform(call());
  for (let i = 0; i < 5; i++) await new Promise((r) => setImmediate(r));
  for (const fire of timers) fire();
  done({ text: "after" });
  assert.deepEqual(JSON.parse(await answer), { result: { text: "after" } });
});

test("what the call requires and limits() does not offer is missing, and sample is not called", async () => {
  const needs = call({ requires: ["webSearch"] });
  for (const limits of [async () => ({}), async () => undefined, () => Promise.reject(new Error("no")), undefined]) {
    const s = sampling(() => ({ text: "x" }), limits);
    assert.deepEqual(await perform(host(s.sample).claude, needs), { missing: "webSearch" });
    assert.equal(s.calls.length, 0);
  }
  const s = sampling(() => ({ text: "x" }), async () => ({ webSearch: true }));
  assert.deepEqual(await perform(host(s.sample).claude, needs), { result: { text: "x" } });
});

test("an answer that cannot be written as JSON still answers, and a lone surrogate is replaced", async () => {
  const odd = sampling(() => ({ text: 1n }));
  assert.equal(await createModel({ claude: () => host(odd.sample).claude }).perform(call()), "");
  const half = sampling(() => ({ text: "a\ud800b\ud83d\ude00", sources: [{ url: "\udc00", title: "t" }] }));
  const said = await perform(host(half.sample).claude);
  assert.equal(said.result.text, "a�b\ud83d\ude00");
  assert.equal(said.result.sources[0].url, "�");
});
