import test from "node:test";
import assert from "node:assert/strict";
import { evaluate, tryEval, askClaude } from "../probe-code.js";

/** A sample stand-in whose model writes the code given. @param {{ code?: string[], answer?: string, reject?: any }} [o] */
function fakeSample(o = {}) {
  /** @type {any[]} */
  const calls = [];
  /** @type {string[]} */
  const returned = [];
  const sample = Object.assign(async (/** @type {string} */ prompt, /** @type {any} */ options) => {
    calls.push({ prompt, options });
    for (const code of o.code ?? []) returned.push(await options.tools[0].execute({ code }, {}));
    if (o.reject) throw o.reject;
    return { text: o.answer ?? "34515", truncated: false, modelTierApplied: "quick" };
  }, { limits: async () => ({ maxPromptBytes: 262144 }) });
  return { sample, calls, returned };
}
const claudeWith = (/** @type {any} */ sample) => ({ use: async () => sample });
const SUM = "const n = await wb.numbers(); n.sort((a, b) => b - a); return n[0] + n[1];";

test("evaluate runs code as the body of an async function with wb in scope, and gives a string", async () => {
  const wb = { two: async () => 2 };
  assert.equal(await evaluate("const n = await wb.two(); return n * 21;", wb), "42");
  assert.equal(await evaluate("return 'text';", wb), "text");
  assert.equal(await evaluate("return { a: [1] };", wb), '{"a":[1]}');
  assert.equal(await evaluate("await wb.two();", wb), "undefined");
});

/** A clock and a sleep that lets a violation arrive late, as the browser's event does. @param {string[]} errors @param {string[]} [late] */
const env = (errors, late = []) => {
  let clock = 0;
  return { errors, now: () => (clock += 5), sleep: async () => { errors.push(...late.splice(0)); } };
};

test("tryEval says the evaluation worked, with its time and no violations", async () => {
  const got = await tryEval(env(["an earlier blocked by the content security policy: img-src x"]));
  assert.equal(got.ok, true);
  assert.equal(got.value, "42");
  assert.ok(got.ms > 0);
  assert.deepEqual(got.violations, []);
});

test("tryEval records a refusal's name and message, and the violation that comes after it", async () => {
  const errors = ["old error"];
  const got = await tryEval({
    ...env(errors, ["blocked by the content security policy: script-src eval", "some other error"]),
    makeFunction: () => { throw new EvalError("Refused to evaluate a string as JavaScript"); },
  });
  assert.equal(got.ok, false);
  assert.deepEqual(got.error, { code: "EvalError", message: "Refused to evaluate a string as JavaScript" });
  assert.deepEqual(got.violations, ["blocked by the content security policy: script-src eval"]);
  assert.equal("value" in got, false);
});

test("tryEval is not ok when the function runs and gives something else", async () => {
  const got = await tryEval({ ...env([]), makeFunction: () => async () => 7 });
  assert.equal(got.ok, false);
  assert.equal(got.value, "7");
});

test("askClaude asks once on the quick tier with an eval tool, and records the code, what it returned and the answer", async () => {
  const { sample, calls, returned } = fakeSample({ code: [SUM] });
  const got = await askClaude(claudeWith(sample));
  assert.equal(calls.length, 1);
  assert.equal(calls[0].options.modelTier, "quick");
  assert.equal("cache" in calls[0].options, false);
  const [tool] = calls[0].options.tools;
  assert.equal(tool.name, "eval");
  assert.deepEqual(tool.inputSchema.required, ["code"]);
  assert.doesNotMatch(calls[0].prompt + tool.description, /20683|34515/, "the model cannot know the numbers without running code");
  assert.deepEqual(returned, ["34515"]);
  assert.equal(got.capability, "present");
  assert.equal(got.limits.maxPromptBytes, 262144);
  assert.equal(got.toolRan, true);
  assert.deepEqual(got.toolCalls, [{ code: SUM, returned: "34515" }]);
  assert.equal(got.answer, "34515");
  assert.equal(got.correct, true);
});

test("askClaude reads a grouped number as right, and a wrong or unrun answer as wrong", async () => {
  assert.equal((await askClaude(claudeWith(fakeSample({ code: [SUM], answer: "It is 34,515." }).sample))).correct, true);
  assert.equal((await askClaude(claudeWith(fakeSample({ code: [SUM], answer: "12" }).sample))).correct, false);
  assert.equal((await askClaude(claudeWith(fakeSample({ answer: "34515" }).sample))).correct, false);
});

test("askClaude returns to the model what a failing evaluation threw, as a string", async () => {
  const { sample, returned } = fakeSample({ code: ["return wb.nothing();", "return ("] });
  const got = await askClaude(claudeWith(sample));
  assert.match(returned[0], /^threw: TypeError: /);
  assert.match(returned[1], /^threw: SyntaxError: /);
  assert.equal(got.toolCalls[0].returned, returned[0]);
});

test("askClaude evaluates with the function maker given", async () => {
  const { sample, returned } = fakeSample({ code: [SUM] });
  await askClaude(claudeWith(sample), { makeFunction: () => { throw new EvalError("no eval"); } });
  assert.deepEqual(returned, ["threw: EvalError: no eval"]);
});

test("askClaude records an error's code, and a tool that did not run", async () => {
  const { sample } = fakeSample({ reject: { code: "not_granted", message: "no" } });
  const got = await askClaude(claudeWith(sample));
  assert.deepEqual(got.error, { code: "not_granted", message: "no" });
  assert.equal(got.toolRan, false);
  assert.equal("answer" in got, false);
});

test("askClaude says when there is no claude, or no sample", async () => {
  assert.equal((await askClaude(undefined)).capability, "no window.claude");
  assert.equal((await askClaude({ use: async () => null })).capability, "absent");
});
