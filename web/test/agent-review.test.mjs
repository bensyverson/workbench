// Review probes for the agent's thin layer (rev65ap): a Stop the host never answers, and a request of a core that was replaced.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createAgent } from "../agent.js";

const TOOL = JSON.stringify({ name: "t", description: "d", inputSchema: { type: "object" } });

function core() {
  const calls = [];
  return { calls, core: async (op, args) => { calls.push([op, ...args]); return op === "agenttool" ? { result: "r" } : {}; } };
}

function claudeWith(sample) {
  sample.limits = async () => ({ tools: { maxCount: 4 } });
  return () => ({ use: () => Promise.resolve(sample) });
}

const tick = () => new Promise((r) => setTimeout(r, 5));

test("a Stop the host never answers still ends the request, as cancelled", async () => {
  const a = core();
  // a host that ignores the signal and never settles
  const sample = () => new Promise(() => {});
  const agent = createAgent({ core: a.core, claude: claudeWith(sample) });
  await agent.probe();
  void agent.ask(1, "p", TOOL);
  await tick();
  agent.abort(1);
  await tick();
  assert.deepEqual(a.calls.at(-1), ["agentfailed", 1, "cancelled", "", ""], "the view is not left thinking");
});

test("a request of a core that was replaced reaches no request of the new core", async () => {
  const a = core();
  /** @type {any} */
  let old;
  const sample = (_p, options) => new Promise((_res, rej) => {
    old ??= options;
    options.signal.addEventListener("abort", () => rej(Object.assign(new Error("aborted"), { code: "cancelled" })));
  });
  const agent = createAgent({ core: a.core, claude: claudeWith(sample) });
  await agent.probe();
  void agent.ask(1, "p", TOOL);
  await tick();
  // the core restarted: its requests count from 1 again
  await agent.reenable();
  a.calls.length = 0;
  old.onText({ text: "the old request's words" });
  await old.tools[0].execute({ code: "return 1" });
  await tick();
  assert.deepEqual(a.calls.filter(([op]) => op !== "agentenable"), [], "nothing of the old request is told to the core");
});
