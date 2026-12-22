// web/tools.js carries a Program's tool calls to the artifact's `mcp` and hands back what it said (bench/HOST.md
// `[host.invoke]`). It decides nothing: the core reads the replies. No connector is reached.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createTools } from "../tools.js";
import { USE_MS } from "../claude-use.js";

const call = (extra = {}) => JSON.stringify({ server: "Desk", tool: "file-it", input: '{"a":1,"b":["x"]}', ...extra });

/** A host whose `use("mcp")` gives `mcp`, and what it was asked for. */
function host(mcp) {
  const asked = [];
  const claude = { use: async (name) => { asked.push(name); return mcp; } };
  return { claude, asked };
}

/** An `mcp` that records its calls and answers with `answer`. */
function serving(answer) {
  const calls = [];
  const lists = [];
  const mcp = {
    callTool: async (...args) => { calls.push(args); return answer(); },
    listTools: async (...args) => { lists.push(args); return answer(); },
  };
  return { mcp, calls, lists };
}

/** Timers that fire only when told. */
function timers() {
  const set = [];
  const deps = { setTimer: (fn, ms) => set.push({ fn, ms }), clearTimer: () => {} };
  return { set, deps };
}

const settle = async () => { for (let i = 0; i < 5; i++) await new Promise((r) => setImmediate(r)); };
const tools = (claude, deps = {}) => createTools({ claude: () => claude, ...deps });
const listed = async (claude) => JSON.parse(await tools(claude).list("Desk"));
const performed = async (claude, c = call()) => JSON.parse(await tools(claude).perform(c));

test("callTool is given the server, the tool, the parsed input and no cache", async () => {
  const s = serving(() => ({ content: [{ type: "text", text: "done" }] }));
  const h = host(s.mcp);
  assert.deepEqual(await performed(h.claude), { result: { content: [{ type: "text", text: "done" }] } });
  assert.deepEqual(h.asked, ["mcp"]);
  assert.deepEqual(s.calls, [["Desk", "file-it", { a: 1, b: ["x"] }, { cache: false }]]);
});

test("listTools is given the server, and its answer goes back", async () => {
  const s = serving(() => ({ servers: [] }));
  assert.deepEqual(await listed(host(s.mcp).claude), { result: { servers: [] } });
  assert.deepEqual(s.lists, [["Desk"]]);
});

test("a rejection goes back with its code and message", async () => {
  const s = serving(() => Promise.reject({ code: "tool_error", message: "no", server: "Desk", result: {} }));
  const said = { error: { code: "tool_error", message: "no" } };
  assert.deepEqual(await performed(host(s.mcp).claude), said);
  assert.deepEqual(await listed(host(s.mcp).claude), said);
  const bare = serving(() => Promise.reject("nope"));
  assert.deepEqual(await performed(host(bare.mcp).claude), { error: {} });
});

test("a view with no mcp is missing it, and nothing is called", async () => {
  const none = [undefined, {}, host(null).claude, host(undefined).claude, host({}).claude, { use: () => Promise.reject(new Error("no")) }];
  for (const claude of none) {
    assert.deepEqual(await performed(claude), { missing: "mcp" });
    assert.deepEqual(await listed(claude), { missing: "mcp" });
  }
});

test("a use that never settles is missing after the time limit", async () => {
  const t = timers();
  const claude = { use: () => new Promise(() => {}) };
  const answers = [tools(claude, t.deps).perform(call()), tools(claude, t.deps).list("Desk")];
  await settle();
  assert.deepEqual(t.set.map((s) => s.ms), [USE_MS, USE_MS]);
  for (const s of t.set) s.fn();
  for (const a of answers) assert.deepEqual(JSON.parse(await a), { missing: "mcp" });
});

test("a listing that never comes answers after the time limit, and proves nothing", async () => {
  const t = timers();
  const s = serving(() => new Promise(() => {}));
  const answer = tools(host(s.mcp).claude, t.deps).list("Desk");
  await settle();
  for (const s of t.set) s.fn();
  assert.deepEqual(JSON.parse(await answer), { error: {} });
});

test("a call has no time limit", async () => {
  const t = timers();
  let done;
  const s = serving(() => new Promise((r) => { done = r; }));
  const answer = tools(host(s.mcp).claude, t.deps).perform(call());
  await settle();
  for (const s of t.set) s.fn();
  done({ content: [] });
  assert.deepEqual(JSON.parse(await answer), { result: { content: [] } });
});

test("an mcp that gave nothing is asked for again, and one that came is kept", async () => {
  const s = serving(() => ({ content: [] }));
  const given = [null, s.mcp];
  let asked = 0;
  const t = tools({ use: async () => given[Math.min(asked++, 1)] });
  assert.deepEqual(JSON.parse(await t.perform(call())), { missing: "mcp" });
  await t.perform(call());
  await t.perform(call());
  assert.equal(asked, 2);
  assert.equal(s.calls.length, 2);
});

test("neither ever rejects, and a lone surrogate is replaced", async () => {
  const odd = serving(() => ({ content: 1n }));
  assert.equal(await tools(host(odd.mcp).claude).perform(call()), "");
  assert.equal(await tools(host(odd.mcp).claude).list("Desk"), "");
  const half = serving(() => ({ content: [{ type: "text", text: "a\ud800" }] }));
  assert.equal((await performed(host(half.mcp).claude)).result.content[0].text, "a\ufffd");
  const s = serving(() => ({ content: [] }));
  for (const bad of ["", "nonsense", "null", call({ input: "{" })]) {
    assert.equal(await tools(host(s.mcp).claude).perform(bad), "");
  }
  assert.equal(s.calls.length, 0);
});
