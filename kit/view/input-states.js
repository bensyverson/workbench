// What a bound native input can send, read from its markup as a browser reads the element (issue wBZMvp). The render
// check judges a view by the events its markup can send, and a bound input's value is a person's: so this lists every
// state a person can put the element in (a select's options, and none of them where it is `multiple`, a radio's value, each step of a range, a typed number's
// ends, a text as long as `maxlength` lets it be), each as the element the shell would read. The shell's own
// `inputValue` and `clampInput` (gestures.js) then turn a state into what is sent: nothing here decides a value.

import { pageAttrs, clampInput } from "./gestures.js";

/** @typedef {import("./markup.js").MarkupNode} MarkupNode */
/**
 * A native input as the shell reads it from the page: what `inputValue` and `clampInput` take.
 * @typedef {{ localName: string, type: string, value: string, checked: boolean, min: string, max: string }} InputState
 */

/** The types of <input> a browser knows; any other is text. */
const INPUT_TYPES = Object.freeze(["hidden", "text", "search", "tel", "url", "email", "password", "date", "month", "week", "time", "datetime-local", "number", "range", "color", "checkbox", "radio", "file", "submit", "image", "reset", "button"]);
/** The types a person types any text into, up to `maxlength`. */
const TEXT_TYPES = Object.freeze(["text", "search", "tel", "url", "email", "password"]);
/** The types that send their own format, whatever `maxlength` says: each one's shortest value and its longest. */
const FORMATS = Object.freeze(/** @type {Record<string, string[]>} */ ({ date: ["", "275760-09-13"], month: ["", "275760-09"], week: ["", "275760-W37"], time: ["", "23:59:59.999"], "datetime-local": ["", "275760-09-13T23:59:59.999"], color: ["#000000", "#ffffff"] }));
/** The types no person's gesture changes: an input or change event never comes from one. */
const INERT_TYPES = Object.freeze(["hidden", "submit", "reset", "button", "image"]);
/** A text with no limit is judged at this length, over any a Control is likely to declare. */
export const UNLIMITED_TEXT = 2 ** 20 + 1;
/** The most steps of a range input that are each judged; a longer run is sampled at its ends and its first step. */
const MOST_STEPS = 512;

/** One text of each length asked for, made once. @type {Map<number, string>} */
const fillers = new Map();
/** @param {number} n */
const filler = (n) => { if (!fillers.has(n)) fillers.set(n, "x".repeat(n)); return /** @type {string} */ (fillers.get(n)); };

/** A number as HTML writes one (a valid floating-point number), or null: what a browser reads a range's min, max and step by. @param {string | undefined} text */
const htmlNumber = (text) => (typeof text === "string" && /^-?(\d+(\.\d+)?|\.\d+)([eE][+-]?\d+)?$/.test(text) ? Number(text) : null);
/** How many decimals a number is written with. @param {number} n */
const decimals = (n) => { const [m, e = "0"] = String(n).split("e"); return Math.max(0, (m.split(".")[1]?.length ?? 0) - Number(e)); };
/** `maxlength` as a browser reads it: a whole number of at least 0, after any white space, or none. @param {string | undefined} text */
const maxLengthOf = (text) => { const m = typeof text === "string" ? /^[\t\n\f\r ]*\+?(\d+)/.exec(text) : null; return m ? Number(m[1]) : null; };
/** The text an element holds. @param {MarkupNode} n @returns {string} */
const textOf = (n) => n.children.map((c) => (typeof c === "string" ? c : textOf(c))).join("");

/**
 * The values a range input can hold, as a browser holds it: from `min` (0 when it has none) by `step` (1) to the last
 * step at or under `max` (100), each the decimal a browser gives.
 * @param {Record<string, string>} a @returns {number[]}
 */
function rangeValues(a) {
  const min = htmlNumber(a.min) ?? 0, max = Math.max(min, htmlNumber(a.max) ?? 100);
  if (String(a.step).toLowerCase() === "any") return min === max ? [min] : [min, min + (max - min) * 0.381966, max];
  const given = htmlNumber(a.step), step = given !== null && given > 0 ? given : 1;
  const places = Math.min(20, Math.max(decimals(min), decimals(step)));
  const at = (/** @type {number} */ k) => Number((min + k * step).toFixed(places));
  const last = Math.floor((max - min) / step + 1e-9);
  if (!Number.isFinite(last)) return [min, max];
  if (last < MOST_STEPS) return Array.from({ length: last + 1 }, (_, k) => at(k));
  return [at(0), at(1), at(last)];
}

/**
 * The numbers a person can leave a number input at, before the shell holds them to its `min` and `max`: the largest
 * and the smallest there are, 0 (an emptied input's `Number("")`), and one inside the shell's hold that is no whole
 * number, since a number input takes whatever is typed.
 * @param {{ min: string, max: string }} el @returns {number[]}
 */
function typedNumbers(el) {
  const lo = clampInput(-Number.MAX_VALUE, el), hi = clampInput(Number.MAX_VALUE, el);
  const base = lo > -Number.MAX_VALUE ? lo : hi < Number.MAX_VALUE ? hi - 1 : 0;
  const part = Number.isInteger(base) ? base + 0.5 : base;
  return [-Number.MAX_VALUE, Number.MAX_VALUE, 0, ...(part > lo && part < hi ? [part] : [])];
}

/**
 * Every state a person can put a bound native input in. `problem` says why the element's values cannot be listed (a
 * type no person changes, or a file's path, which is the browser's own); a disabled element has no states and no
 * problem, since it sends nothing.
 * @param {MarkupNode} node @returns {{ states: InputState[], problem: import("./gestures.js").GestureProblem | null }}
 */
export function inputStates(node) {
  const { attrs: a } = pageAttrs(node);
  const localName = node.tag.toLowerCase();
  const typed = (a.type ?? "").toLowerCase();
  const type = localName === "input" ? (INPUT_TYPES.includes(typed) ? typed : "text") : localName === "select" ? "select-one" : localName;
  /** @param {string} value @param {boolean} [checked] @returns {InputState} */
  const state = (value, checked = false) => ({ localName, type, value, checked, min: a.min ?? "", max: a.max ?? "" });
  /** @param {string} message @param {string} fix */
  const no = (message, fix) => ({ states: [], problem: { message: `<${node.tag} type="${type}">: ${message}`, fix } });
  if ("disabled" in a) return { states: [], problem: null };
  if (localName === "select") {
    /** @type {InputState[]} */
    const states = [];
    /** @param {Array<MarkupNode | string>} nodes */
    const options = (nodes) => {
      for (const n of nodes) {
        if (typeof n === "string") continue;
        const own = pageAttrs(n).attrs;
        if ("disabled" in own) continue;
        // an option with no value attribute sends its text, white space stripped and collapsed
        if (n.tag.toLowerCase() === "option") states.push(state(own.value ?? textOf(n).trim().replace(/[\t\n\f\r ]+/g, " "))); else options(n.children);
      }
    };
    options(node.children);
    // with `multiple` a person can let go of every option, and the select's value is then "" (the value of one with
    // several chosen is its first's, so each option is still one state)
    if ("multiple" in a && states.length && !states.some((s) => s.value === "")) states.push({ ...state(""), type: "select-multiple" });
    return { states, problem: null };
  }
  if (localName === "textarea" || TEXT_TYPES.includes(type)) return { states: [state(""), state(filler(maxLengthOf(a.maxlength) ?? UNLIMITED_TEXT))], problem: null };
  if (type === "checkbox") return { states: [state(a.value ?? "on", true), state(a.value ?? "on", false)], problem: null };
  if (type === "radio") return { states: [state(a.value ?? "on", true)], problem: null };
  if (type === "range") return { states: rangeValues(a).map((v) => state(String(v))), problem: null };
  if (type === "number") return { states: typedNumbers(state("")).map((v) => state(String(v))), problem: null };
  if (Object.hasOwn(FORMATS, type)) return { states: FORMATS[type].map((v) => state(v)), problem: null };
  if (INERT_TYPES.includes(type)) return no("a person never changes an input of this type, so a bound one sends nothing", 'bind an input a person changes (type="range", "number", "checkbox", "radio" or "text"), or send with a click: wb-value on an element that is no native input');
  return no("a file input's value is a path the browser makes up, which no check can judge", 'bind an <input type="text" …/>, or read the file in a custom element');
}
