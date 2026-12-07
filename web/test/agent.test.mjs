// The agent's thin layer: it calls `sample` with the prompt and the tool the core made, forwards each tool call and its answer,
// and tells the core how `sample` ended by its code. It decides nothing.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createAgent } from "../agent.js";

const TOOL = JSON.stringify({ name: "t", description: "d", inputSchema: { type: "object" } });

/** A core that records its calls and answers a tool call with a result. */
function core() {
  const calls = [];
  return { calls, core: async (op, args) => { calls.push([op, ...args]); return op === "agenttool" ? { result: `result of ${args[1]}` } : {}; } };
}

/** A `claude` whose `use("sample")` resolves to `sample`, which has `limits`. */
function claudeWith(sample, tools = true) {
  sample.limits = async () => (tools ? { tools: { maxCount: 4 } } : {});
  return () => ({ use: (name) => (name === "sample" ? Promise.resolve(sample) : Promise.reject(new Error("no"))) });
}

test("the core is told sample is there only when it takes tools", async () => {
  const a = core();
  await createAgent({ core: a.core, claude: claudeWith(async () => ({ text: "" })) }).probe();
  assert.deepEqual(a.calls, [["agentenable", 1]]);
  const b = core();
  await createAgent({ core: b.core, claude: claudeWith(async () => ({ text: "" }), false) }).probe();
  assert.deepEqual(b.calls, []);
  const c = core();
  await createAgent({ core: c.core, claude: () => undefined }).probe();
  assert.deepEqual(c.calls, [], "no host: no Ask view");
});

test("a call of the tool goes to the core and its answer comes back as the tool's result", async () => {
  const a = core();
  let seen;
  const sample = async (prompt, options) => {
    seen = { prompt, name: options.tools[0].name };
    options.onText({ text: "thinking" });
    const out = await options.tools[0].execute({ code: "return 1" }, {});
    return { text: `done: ${out}`, truncated: false };
  };
  const agent = createAgent({ core: a.core, claude: claudeWith(sample) });
  await agent.probe();
  await agent.ask(3, "the prompt", TOOL);
  assert.deepEqual(seen, { prompt: "the prompt", name: "t" });
  assert.deepEqual(a.calls.slice(1), [
    ["agenttext", 3, "thinking"],
    ["agenttool", 3, "return 1"],
    ["agentdone", 3, "done: result of return 1", 0],
  ]);
});

test("a rejection is told to the core by its code, reason and the text so far", async () => {
  const a = core();
  const sample = async () => { throw { code: "rate_limited", reason: "usage_limit", text: "part" }; };
  const agent = createAgent({ core: a.core, claude: claudeWith(sample) });
  await agent.probe();
  await agent.ask(4, "p", TOOL);
  assert.deepEqual(a.calls.at(-1), ["agentfailed", 4, "rate_limited", "usage_limit", "part"]);
});

test("an abort cancels the call of that request and no other", async () => {
  const a = core();
  const signals = [];
  const sample = (prompt, options) => new Promise((_, reject) => {
    signals.push(options.signal);
    options.signal.addEventListener("abort", () => reject({ code: "cancelled" }));
  });
  const agent = createAgent({ core: a.core, claude: claudeWith(sample) });
  await agent.probe();
  const one = agent.ask(1, "p", TOOL);
  const two = agent.ask(2, "p", TOOL);
  agent.abort(1);
  await one;
  assert.equal(signals[0].aborted, true);
  assert.equal(signals[1].aborted, false);
  assert.deepEqual(a.calls.at(-1), ["agentfailed", 1, "cancelled", "", ""]);
  agent.abort(2);
  await two;
});

test("a fresh core is told again, and only after sample resolved", async () => {
  const a = core();
  const agent = createAgent({ core: a.core, claude: claudeWith(async () => ({ text: "" })) });
  await agent.reenable();
  assert.deepEqual(a.calls, []);
  await agent.probe();
  await agent.reenable();
  assert.deepEqual(a.calls, [["agentenable", 1], ["agentenable", 1]]);
});

test("each update of the answer reaches the core as the whole answer so far, before sample ends", async () => {
  const a = core();
  const sample = async (prompt, options) => {
    options.onText({ text: "Hel" });
    await new Promise((r) => setTimeout(r, 0));
    options.onText({ text: "Hello" });
    await new Promise((r) => setTimeout(r, 0));
    assert.deepEqual(a.calls.slice(1), [["agenttext", 5, "Hel"], ["agenttext", 5, "Hello"]], "both told while sample still runs");
    return { text: "Hello there", truncated: false };
  };
  const agent = createAgent({ core: a.core, claude: claudeWith(sample) });
  await agent.probe();
  await agent.ask(5, "p", TOOL);
  assert.deepEqual(a.calls.at(-1), ["agentdone", 5, "Hello there", 0]);
});

test("while the Events panel is on, each call of sample and each update of its text is logged, and nothing else changes", async () => {
  const a = core();
  const lines = [];
  const sample = async (prompt, options) => {
    options.onText({ text: "Hel" });
    options.onText({ text: "Hello" });
    options.onText("odd");
    return { text: "Hello", truncated: false };
  };
  const agent = createAgent({ core: a.core, claude: claudeWith(sample), log: () => (l) => lines.push(l) });
  await agent.probe();
  await agent.ask(7, "prompt", TOOL);
  assert.deepEqual(lines.slice(0, 4), ["sample 7 start prompt=6", "sample 7 text length=3 delta=3", "sample 7 text length=5 delta=2", "sample 7 text of an unexpected shape: string "]);
  assert.equal(lines.at(-1), "sample 7 end text=5 truncated=0");
  const quiet = core();
  await createAgent({ core: quiet.core, claude: claudeWith(sample), log: () => undefined }).ask(8, "p", TOOL);
  assert.ok(quiet.calls.every((c) => c[0] !== "log"), "with the panel off nothing is logged");
});
