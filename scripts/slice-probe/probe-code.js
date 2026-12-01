// Can the page run model-written code as the body of an async function, and does a `sample` call whose tool does so
// work end to end? Published beside probe.js; what it uses of the page is handed to it.

/** @param {unknown} text @param {number} [max] */
export const clip = (text, max = 600) => { const s = String(text); return s.length > max ? `${s.slice(0, max)}…` : s; };

/** @param {any} e  an Error, or a capability's `{ code, message }` */
export const failure = (e) => ({ code: String(e?.code ?? e?.name ?? "unknown"), message: clip(e?.message ?? e) });

const AsyncFunction = /** @type {FunctionConstructor} */ (Object.getPrototypeOf(async () => {}).constructor);

/** @typedef {(param: string, body: string) => (scope: unknown) => Promise<unknown>} MakeFunction */

/** @type {MakeFunction} */
const asyncFunction = (param, body) => /** @type {any} */ (new AsyncFunction(param, body));

/**
 * Runs `code` as the body of an async function with `wb` in scope, and gives what it returns as a string.
 * @param {string} code @param {unknown} wb @param {MakeFunction} [makeFunction]
 */
export async function evaluate(code, wb, makeFunction = asyncFunction) {
  const value = await makeFunction("wb", code)(wb);
  return typeof value === "string" ? value : String(JSON.stringify(value));
}

const VIOLATION = /content security policy/;
/** A violation's event is queued: it comes after the throw. */
const VIOLATION_WAIT_MS = 200;

/**
 * One evaluation of the page's own code, with no model: whether the platform allows it.
 * @param {{ errors: string[], now: () => number, sleep: (ms: number) => Promise<unknown>, makeFunction?: MakeFunction }} env
 *   `errors`: the page's list, appended to as they come, content security policy violations among them
 * @returns {Promise<Record<string, any>>}
 */
export async function tryEval({ errors, now, sleep, makeFunction }) {
  const seen = errors.length;
  /** @type {Record<string, any>} */
  const out = { ok: false };
  const before = now();
  try {
    out.value = clip(await evaluate("const n = await wb.two(); return n * 21;", { two: async () => 2 }, makeFunction));
    out.ok = out.value === "42";
  } catch (e) { out.error = failure(e); }
  out.ms = Math.round(now() - before);
  await sleep(VIOLATION_WAIT_MS);
  out.violations = errors.slice(seen).filter((e) => VIOLATION.test(e)).map((e) => clip(e));
  return out;
}

/** What the tool's `wb` gives; only running code tells the model these. */
const NUMBERS = [4104, 20683, 1729, 13832];
const EXPECTED = "34515";
const EVAL_PROMPT = "Use the eval tool to find the sum of the two largest numbers that `await wb.numbers()` returns. Then reply with only that sum.";

/**
 * One `sample` call with one page tool that evaluates what the model writes, and what came of it.
 * @param {any} claude  `window.claude`, or undefined
 * @param {{ now?: () => number, makeFunction?: MakeFunction }} [env]
 * @returns {Promise<Record<string, any>>}
 */
export async function askClaude(claude, { now = Date.now, makeFunction } = {}) {
  if (!claude) return { capability: "no window.claude" };
  const sample = await claude.use("sample");
  if (!sample) return { capability: "absent" };
  /** @type {Record<string, any>} */
  const out = { capability: "present" };
  try { out.limits = await sample.limits(); } catch (e) { out.limitsError = failure(e); }
  /** @type {{ code: string, returned: string }[]} */
  const calls = [];
  const wb = { numbers: async () => [...NUMBERS] };
  const tool = {
    name: "eval",
    description: "Runs JavaScript: `code` is the body of an async function with `wb` in scope, and what it returns comes back as a string. `await wb.numbers()` gives an array of numbers.",
    inputSchema: { type: "object", properties: { code: { type: "string" } }, required: ["code"] },
    execute: async (/** @type {any} */ input) => {
      const code = String(input?.code);
      let returned;
      try { returned = await evaluate(code, wb, makeFunction); } catch (e) { returned = `threw: ${failure(e).code}: ${failure(e).message}`; }
      calls.push({ code: clip(code), returned: clip(returned) });
      return returned;
    },
  };
  const before = now();
  try {
    const r = await sample(EVAL_PROMPT, { modelTier: "quick", tools: [tool] });
    const ran = calls.some((c) => !c.returned.startsWith("threw: "));
    Object.assign(out, { answer: clip(r.text), correct: ran && String(r.text).replaceAll(",", "").includes(EXPECTED), truncated: r.truncated, modelTierApplied: r.modelTierApplied });
  } catch (e) { out.error = failure(e); }
  return Object.assign(out, { toolRan: calls.length > 0, toolCalls: calls.slice(0, 5), ms: Math.round(now() - before) });
}
