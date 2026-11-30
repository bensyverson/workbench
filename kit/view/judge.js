// What a view can send, asked of the host's judge: the one way both checks (a render view's markup, check.js; a
// panel's tree, panel-check.js) hold a send to the host's rules, so neither keeps rules of its own.

import { sendDetail, bindDetail, inputValue, clampInput } from "./gestures.js";
import { inputStates } from "./input-states.js";

/**
 * The host's judge of one view event: the refusals the host would answer the event with (`type` and `detail` as the
 * view dispatches them), empty when it would take it. It has no effect: nothing is logged, played or committed.
 * A refusal's `fix`, when the host gives one, is what the check says in place of its own.
 * @typedef {(type: import("./gestures.js").SendEvent, detail: Record<string, unknown>) => Array<{ code: string, message: string, fix?: string }>} ViewJudge
 */
/** @typedef {Exclude<import("./gestures.js").Gesture, { kind: "grip" }>} Sender  a gesture that sends: a click or a bound input */
/**
 * What the judge said of every event a gesture can send: `problem` when its values cannot be listed, else each value
 * refused (as sent) with the host's first refusal, of `total` values.
 * @typedef {{ problem: import("./gestures.js").GestureProblem | null, refused: Array<{ value: unknown, no: { code: string, message: string, fix?: string } }>, total: number }} Judged
 */

/** The longest text a message prints; a longer one is described. */
const SHOWN_TEXT = 64;
/** A value as a message shows it. @param {unknown} value @returns {string} */
export function showValue(value) {
  if (typeof value === "string") return value.length > SHOWN_TEXT ? `a text of ${value.length} characters` : JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map(showValue).join(",")}]`;
  if (value !== null && typeof value === "object") return `{${Object.entries(value).map(([k, v]) => `${JSON.stringify(k)}:${showValue(v)}`).join(",")}}`;
  return JSON.stringify(value) ?? String(value);
}

/**
 * A click sends its value once, as a commit. A bound input sends a preview and a commit of each value a person can
 * leave it at (input-states.js), through the shell's own `inputValue` and `clampInput`: no value is decided here.
 * @param {ViewJudge} judge @param {Sender} g @returns {Judged}
 */
export function judgeSends(judge, g) {
  const refusal = (/** @type {Record<string, unknown>} */ detail) => judge(g.event, detail)[0] ?? null;
  if (g.kind === "send") {
    const no = refusal(sendDetail(g, 0));
    return { problem: null, refused: no ? [{ value: g.value, no }] : [], total: 1 };
  }
  const { states, problem } = inputStates(g.node);
  /** @type {Judged["refused"]} */
  const refused = [];
  for (const el of states) {
    const value = clampInput(inputValue(el), el);
    const no = refusal(bindDetail(g, value, "preview", 0)) ?? refusal(bindDetail(g, value, "commit", 0));
    if (no) refused.push({ value: bindDetail(g, value, "commit").value, no });
  }
  return { problem, refused, total: states.length };
}
