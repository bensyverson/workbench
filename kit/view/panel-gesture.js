// A panel's send as the view element's gesture of the same target: the one reading both the load check
// (panel-check.js) and the page (panel-draw.js) use, so the page sends nothing the check did not judge.

/** @import { SendSite } from "../panel/panel.js" */

/** A part's send's one target (a tool's `act` has none). @param {Record<string, any>} send */
export const targetOf = (send) => {
  const kind = /** @type {"control" | "param" | "edit"} */ ("control" in send ? "control" : "param" in send ? "param" : "edit");
  return { kind, name: String(send[kind]) };
};

/**
 * A press sends its value once; a slider is a bound range input, with no step meaning any number in its range.
 * @param {Pick<SendSite, "send" | "range">} site  `range` for a slider's send only
 * @returns {import("./judge.js").Sender}
 */
export function gestureOfSend(site) {
  const send = /** @type {Record<string, any>} */ (site.send);
  // a tool's: it is sent as it is written, and a slider has none
  if ("act" in send) return { kind: "send", node: { tag: "div", attrs: {}, children: [] }, event: /** @type {any} */ ("wb-act"), name: String(send.act), value: send.with };
  const { kind, name } = targetOf(send);
  const event = /** @type {const} */ (`wb-${kind}`);
  const range = site.range;
  if (!range) return { kind: "send", node: { tag: "div", attrs: {}, children: [] }, event, name, value: send.value };
  const node = { tag: "input", attrs: rangeAttrs(range), children: [] };
  return { kind: "bind", node, event, name, field: kind === "control" ? send.field ?? "value" : null, value: kind === "control" ? send.value : undefined };
}

/** A slider's range input. @param {{ min: number, max: number, step?: number }} range @returns {Record<string, string>} */
export const rangeAttrs = (range) => ({ type: "range", min: String(range.min), max: String(range.max), step: range.step === undefined ? "any" : String(range.step) });
