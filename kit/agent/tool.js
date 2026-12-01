// The one tool the in-page agent has: `eval` runs its code as the body of an async function with `wb` (scope.js) and a
// console that is captured, and answers with a string. The code runs with the page's own privileges: `wb` is what it is
// given, not a boundary around it.

import { createScope } from "./scope.js";
import { printed, cut } from "./format.js";

/** @import { LoadEnv } from "../core/load.js" */
/** @import { Core, Call } from "./scope.js" */

/** How long one call may take: under the 150 s `sample` gives a tool. */
export const EVAL_TIMEOUT_MS = 30_000;
/** The share of a call's time a play or a check in it may take, so it comes back cut and the code can say so. */
const PLAY_SHARE = 0.8;
/** The name the code has in a stack. */
const CODE_NAME = "wb-eval.js";

/**
 * What a page is told of each call, to show it: `result` is what the model was answered; `applied` the undo steps the
 * call added, and `changed` whether there were any.
 * @typedef {{ code: string, result: string, error: boolean, changed: boolean, applied: number }} Step
 */

/** `body` as the body of an async function. Needs `'unsafe-eval'`, which an artifact's page has (M0). @param {string} body */
const compile = (body) => /** @type {(wb: unknown, console: unknown) => Promise<unknown>} */ (/** @type {unknown} */ (
  new Function("wb", "console", `"use strict"; return (async () => {\n${body}\n})();\n//# sourceURL=${CODE_NAME}`)
));

/** @param {string} stack @returns {number | null} */
function frameLine(stack) {
  const found = new RegExp(`${CODE_NAME.replace(".", "\\.")}:(\\d+):\\d+`).exec(stack);
  return found ? Number(found[1]) : null;
}

/** The lines an engine counts before the code's first, found by throwing on it. */
let before = /** @type {number | null} */ (null);
async function linesBefore() {
  if (before === null) {
    try { await compile("throw new Error();")(null, null); } catch (e) { before = (frameLine(/** @type {Error} */ (e).stack ?? "") ?? 1) - 1; }
  }
  return before ?? 0;
}

/** A console whose lines are kept. @param {string[]} lines */
function capture(lines) {
  const as = (/** @type {string} */ prefix) => (/** @type {unknown[]} */ ...args) => { lines.push(prefix + args.map(printed).join(" ")); };
  return { log: as(""), info: as(""), debug: as(""), warn: as("warn: "), error: as("error: ") };
}

/**
 * The tool for one request of the workbench the Core holds now: its calls refuse to write once another is opened.
 * `undoRequest` undoes all its calls changed, for the page to offer.
 * @param {object} given
 * @param {Core} given.core
 * @param {LoadEnv} given.env  the Core's own
 * @param {(step: Step) => void} [given.onStep]
 * @param {AbortSignal} [given.signal]  the request's: once aborted, nothing is changed
 * @param {number} [given.timeoutMs]
 */
export function createEvalTool({ core, env, onStep, signal, timeoutMs = EVAL_TIMEOUT_MS }) {
  const scope = createScope({ core, env });

  /**
   * @param {string} code @param {AbortSignal[]} signals
   * @returns {Promise<{ result: string, error: boolean, applied: number }>}
   */
  async function evaluate(code, signals) {
    /** @type {string[]} */
    const logs = [];
    /** Where in the code each error thrown by a `wb` call was thrown from. @type {WeakMap<object, string>} */
    const sites = new WeakMap();
    let closed = false;
    let end = () => {};
    const ended = /** @type {Promise<void>} */ (new Promise((resolve) => { end = () => resolve(undefined); }));
    const stopped = () => signals.some((s) => s.aborted);
    const stoppedWhy = "the request was stopped";
    /** @type {Call} */
    const call = {
      over: () => (stopped() ? stoppedWhy : closed ? "this eval call is over" : null),
      deadline: Date.now() + timeoutMs * PLAY_SHARE,
      ended,
      pending: [],
      applied: 0,
      placed: (e, stack) => { if (e !== null && typeof e === "object") sites.set(e, stack); },
    };
    const offset = await linesBefore();
    /** @param {string} tail @param {boolean} error */
    const answer = (tail, error) => ({
      result: cut([...(logs.length ? [`logs:\n${logs.join("\n")}`] : []), ...(tail ? [tail] : [])].join("\n---\n")),
      error,
      applied: call.applied,
    });
    /** @param {unknown} e @param {boolean} [ran] */
    const failed = (e, ran = true) => {
      let said = "Error: what was thrown cannot be read";
      let own = null;
      // the code may throw anything, and reading it may throw again
      try {
        const error = /** @type {{ name?: string, message?: string, stack?: string }} */ (e instanceof Object ? e : { message: String(e) });
        said = `${error.name ?? "Error"}: ${error.message}`;
        own = frameLine(error.stack ?? "") ?? (e instanceof Object ? frameLine(sites.get(e) ?? "") : null);
      } catch { /* what was said before the read that threw */ }
      return answer([
        said,
        ...(own === null ? [] : [`  at line ${own - offset} of your code`]),
        ...(ran ? [] : ["  the code did not run"]),
        ...(call.applied ? ["note: the text in force was changed by this call before the error"] : []),
      ].join("\n"), true);
    };
    /** The call's writes, those its writes started too. */
    const settled = async () => { for (let n = 0; n < call.pending.length;) { n = call.pending.length; await Promise.all(call.pending); } };

    if (stopped()) return failed(new Error(`${stoppedWhy}, so the code was not run`));
    /** @type {ReturnType<typeof compile>} */
    let body;
    try { body = compile(code); } catch (e) { return failed(e, false); }

    /** @type {ReturnType<typeof setTimeout> | undefined} */
    let timer;
    let abort = () => {};
    const givenUp = new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error(`the code ran past ${timeoutMs / 1000} s and was given up on. Nothing it does from now on can change the text; a loop that never awaits cannot be stopped at all`)), timeoutMs);
      abort = () => reject(new Error(`${stoppedWhy}. Nothing the code does from now on can change the text`));
      for (const s of signals) s.addEventListener("abort", abort);
    });
    try {
      const value = await Promise.race([body(scope.wbFor(call), capture(logs)), givenUp]);
      // a write the code did not await is still one it asked for
      await Promise.race([settled(), givenUp]);
      if (value !== undefined) return answer(printed(value), false);
      return answer(logs.length ? "" : `(nothing was returned or logged; the text in force ${call.applied ? "changed" : "did not change"})`, false);
    } catch (e) {
      closed = true;
      // A write already started is refused before it applies, or is done: either way the count is then right. Once the
      // call is stopped or out of time, one past its last check finishes within this turn and no other can write, so
      // none is waited for longer: its build may never end
      await Promise.race([settled(), givenUp.catch(() => new Promise((r) => setTimeout(r, 0)))]);
      return failed(e);
    } finally {
      closed = true;
      end();
      clearTimeout(timer);
      for (const s of signals) s.removeEventListener("abort", abort);
    }
  }

  const tool = {
    name: "eval",
    description: "Runs JavaScript in the workbench page, as the body of an async function with `wb` (the workbench) and `console` in scope. Answers with what the code returns and logs. Use `return` and `await`.",
    inputSchema: {
      type: /** @type {const} */ ("object"),
      properties: { code: { type: "string", description: "the body of an async function" } },
      required: ["code"],
    },
    /** @param {Record<string, unknown>} input @param {{ signal?: AbortSignal }} [context] @returns {Promise<string>} */
    async execute(input, context) {
      const code = input?.code;
      if (typeof code !== "string") return "Error: eval takes { code }, the body of an async function";
      const signals = [signal, context?.signal].filter((s) => s !== undefined);
      const { result, error, applied } = await evaluate(code, signals);
      onStep?.({ code, result, error, changed: applied > 0, applied });
      return result;
    },
  };

  return { tool, undoRequest: scope.undoRequest };
}
