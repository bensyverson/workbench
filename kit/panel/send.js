// The shapes of `send`. Only shapes are checked here: whether a part or a tool declares the name, and which view may
// send which, is the load check's to say.

import { isData, isRecord } from "./values.js";

const KINDS = /** @type {const} */ (["control", "param", "edit"]);
const TARGET = /^(arg|param)\..+/;

export const SEND_FIX = 'use { control: "<input>", value: <record> }, { param: "<param>", value: <value> } or { edit: "arg.<address>", value: <value> }; a tool\'s view uses { act: "<action>", with: <data> }';
export const SLIDER_FIX = 'a slider adds the number itself: use { param: "<param>" }, { edit: "arg.<address>" } or { control: "<input>", field: "<field>", value: { <the other fields> } }';

/** The one of control, param or edit a record names, or what is wrong. @param {Record<string, unknown>} record */
function kindOf(record) {
  if ("act" in record) return { fault: "a slider cannot act: an act is a tool's send, of a press" };
  const kinds = KINDS.filter((k) => k in record);
  if (kinds.length !== 1) return { fault: "send names exactly one of control, param or edit" };
  const [kind] = kinds;
  const name = record[kind];
  if (typeof name !== "string" || !name || (kind === "edit" && !TARGET.test(name))) return { fault: `send has a wrong ${kind}` };
  return { kind };
}

/** What is wrong with a tool's send, or null. @param {Record<string, unknown>} send */
function actFault(send) {
  const extra = Object.keys(send).find((k) => k !== "act" && k !== "with");
  if (extra) return `send has an unknown key "${extra}"`;
  if (typeof send.act !== "string" || !send.act) return "send has a wrong act";
  return isRecord(send.with) && isData(send.with) ? null : "a tool's act takes with: its data, a plain object";
}

/**
 * What is wrong with the send of a press, or null.
 * @param {unknown} send
 * @returns {string | null}
 */
export function sendFault(send) {
  if (!isRecord(send)) return "send is data, a plain object";
  if ("act" in send) return actFault(send);
  const { kind, fault } = kindOf(send);
  if (!kind) return fault ?? null;
  const extra = Object.keys(send).find((k) => k !== kind && k !== "value");
  if (extra) return `send has an unknown key "${extra}"`;
  if (!("value" in send)) return `send with ${kind} needs value`;
  if (send.value === undefined || !isData(send.value)) return "send value is data: strings, numbers, booleans, null, and lists and objects of them";
  return kind === "control" && !isRecord(send.value) ? "send to a control has a record as its value" : null;
}

/**
 * What is wrong with a slider's send, which leaves the value out, or null.
 * @param {unknown} send
 * @returns {string | null}
 */
export function sliderSendFault(send) {
  if (!isRecord(send)) return "send is data, a plain object";
  const { kind, fault } = kindOf(send);
  if (!kind) return fault ?? null;
  const allowed = kind === "control" ? ["control", "field", "value"] : [kind];
  const extra = Object.keys(send).find((k) => !allowed.includes(k));
  if (extra) return `a slider's send with ${kind} has no "${extra}"`;
  if (kind !== "control") return null;
  const { field = "value", value = {} } = send;
  if (typeof field !== "string" || !isRecord(value) || !isData(value)) return "a slider's send has a wrong field or value";
  return Object.hasOwn(value, field) ? `value holds "${field}", the field the slider sets` : null;
}
