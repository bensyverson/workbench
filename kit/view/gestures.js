// A render view's gestures, declared in its markup as attributes. The set is small and regular:
//
//   wb-grip="<grip>" [wb-index="<n>"]     this element is the handle of a Grip (of its nth item, for an `each` Grip)
//   wb-control="<input>"                  )  on a native input (input, select, textarea): the input is bound, and
//   wb-param="<param>"                    )  sends a preview while it moves and a commit when it changes;
//   wb-edit="arg.<address>|param.<name>"  )  on any other element: a click sends wb-value
//   wb-field="<field>"                    which field of the Control's record a bound input fills ("value" if left out)
//   wb-value='<JSON>'                     what a click sends; on a bound input, the record's other fields
//   wb-at="<x> <y>"                       the frame point this element lands at (a label, a handle): land.js
//
// Read from the parsed tree (markup.js), so the render check in Node and the shell on the page read them by one rule.
// A gesture attribute is read in any letter case (`pageAttrs`): the browser lower-cases an HTML attribute's name as it
// is set, so `WB-CONTROL` on a button sends, and the patch writes the same lower-case name on an SVG element.

import { walkMarkup } from "./markup.js";

/** @typedef {import("./markup.js").MarkupNode} MarkupNode */
/** @typedef {"wb-control" | "wb-param" | "wb-edit"} SendEvent */
/**
 * @typedef {{ kind: "grip", node: MarkupNode, grip: string, index: number, at: number[] | null }
 *   | { kind: "send", node: MarkupNode, event: SendEvent, name: string, value: unknown }
 *   | { kind: "bind", node: MarkupNode, event: SendEvent, name: string, field: string | null, value: Record<string, unknown> | undefined }} Gesture
 */
/** @typedef {{ message: string, fix: string }} GestureProblem */

export const GESTURE_ATTRS = Object.freeze(["wb-grip", "wb-index", "wb-control", "wb-param", "wb-edit", "wb-field", "wb-value", "wb-at"]);
/** The three attributes that send an event of their own name. */
export const SEND_ATTRS = Object.freeze(/** @type {SendEvent[]} */ (["wb-control", "wb-param", "wb-edit"]));
/** The attributes the shell adds as it lands a framed view (land.js); an author writes none of them. */
export const SHELL_ATTRS = Object.freeze(["wb-layer"]);
/** The native inputs a gesture attribute binds. */
export const NATIVE_INPUTS = Object.freeze(["input", "select", "textarea"]);
/** The HTML elements whose own attributes the shell or the check reads: the native inputs, and a select's options. */
const HTML_CONTROLS = Object.freeze([...NATIVE_INPUTS, "option", "optgroup"]);
/** @param {string} tag */
export const isNativeInput = (tag) => NATIVE_INPUTS.includes(tag.toLowerCase());

/** `wb-at`'s two numbers, or null. @param {string | undefined} text @returns {number[] | null} */
export function atOf(text) {
  if (typeof text !== "string") return null;
  const parts = text.trim().split(/[\s,]+/).map(Number);
  return parts.length === 2 && parts.every(Number.isFinite) && text.trim() !== "" ? parts : null;
}

/** Whether a name is a gesture attribute's, in any letter case. @param {string} name */
const isGestureName = (name) => /^wb-/i.test(name);
/**
 * An attribute's name as the page holds it: a gesture attribute's in lower case on every element, and every name in
 * lower case on an HTML element (`html`), as the browser sets it. An SVG element's own names keep their case.
 * @param {string} name @param {boolean} [html]
 */
export const attrName = (name, html = false) => (html || isGestureName(name) ? name.toLowerCase() : name);

/**
 * An element's attributes as the page holds them, and each pair of names that are one attribute there (written twice
 * in two letter cases; the first is kept). A native input and what it holds (an option) are HTML's: every name of
 * theirs is read in lower case, since the shell reads their `min`, `max` and `value` from the page.
 * @param {MarkupNode} node @returns {{ attrs: Record<string, string>, twice: Array<[string, string]> }}
 */
export function pageAttrs(node) {
  const html = HTML_CONTROLS.includes(node.tag.toLowerCase());
  /** @type {Record<string, string>} */
  const attrs = {};
  /** @type {Record<string, string>} */
  const written = {};
  /** @type {Array<[string, string]>} */
  const twice = [];
  for (const [k, v] of Object.entries(node.attrs)) {
    const name = attrName(k, html);
    if (Object.hasOwn(attrs, name)) { twice.push([written[name], k]); continue; }
    attrs[name] = v;
    written[name] = k;
  }
  return { attrs, twice };
}

/**
 * The tree with every gesture attribute's name in lower case, which is what the frame rule and the patch read. A name
 * written twice in two cases keeps its first (gestureOf says so).
 * @param {Array<MarkupNode | string>} nodes @returns {Array<MarkupNode | string>}
 */
export function normalizeAttrs(nodes) {
  return nodes.map((n) => (typeof n === "string" ? n : { tag: n.tag, attrs: Object.fromEntries(Object.entries(n.attrs).map(([k, v]) => [attrName(k), v]).filter(([k], i, all) => all.findIndex(([x]) => x === k) === i)), children: normalizeAttrs(n.children) }));
}

/** @param {string} tag @param {Record<string, string>} attrs  as the page holds them */
const show = (tag, attrs) => `<${tag}${Object.entries(attrs).filter(([k]) => k.startsWith("wb-")).map(([k, v]) => ` ${k}=${JSON.stringify(v)}`).join("")}>`;

/**
 * One element's gesture, or what is wrong with its gesture attributes. Null and no problems: it declares none.
 * @param {MarkupNode} node @returns {{ gesture: Gesture | null, problems: GestureProblem[] }}
 */
export function gestureOf(node) {
  const { attrs: a, twice } = pageAttrs(node);
  /** @type {GestureProblem[]} */
  const problems = [];
  const bad = (/** @type {string} */ message, /** @type {string} */ fix) => { problems.push({ message: `${show(node.tag, a)}: ${message}`, fix }); };
  for (const [first, second] of twice) bad(`${first} and ${second} are one attribute to the page, which lower-cases its name, and it keeps one of the two values`, "write each attribute once, in lower case");
  // nothing is read from an element whose attributes are ambiguous
  if (twice.length) return { gesture: null, problems };
  for (const k of Object.keys(a)) {
    if (k.startsWith("wb-") && !GESTURE_ATTRS.includes(k) && !SHELL_ATTRS.includes(k)) bad(`${k} is no gesture attribute: they are ${GESTURE_ATTRS.join(", ")}`, "use one of those, or drop the wb- prefix for an attribute of your own");
  }
  if ("wb-at" in a && !atOf(a["wb-at"])) bad(`wb-at is ${JSON.stringify(a["wb-at"])}, not two numbers`, 'write the frame point: wb-at="<x> <y>"');
  const native = isNativeInput(node.tag);
  const named = ["wb-grip", ...SEND_ATTRS].filter((k) => k in a);
  if (named.length > 1) bad(`an element takes one of wb-grip, wb-control, wb-param, wb-edit, and this has ${named.join(" and ")}`, "keep one, and put the other on an element of its own");
  if ("wb-index" in a && !("wb-grip" in a)) bad("wb-index without wb-grip: an index says which item of an each Grip a handle is", 'add wb-grip="<grip>", or remove wb-index');
  if ("wb-field" in a && !native) bad("wb-field on an element that is no native input: a click sends wb-value whole", "put the record in wb-value, or bind an <input …/>");
  else if ("wb-field" in a && !("wb-control" in a)) bad("wb-field without wb-control: only a Control's record has fields", 'add wb-control="<input>", or remove wb-field');
  /** @type {unknown} */
  let value;
  const hasValue = "wb-value" in a;
  if (hasValue) {
    try { value = JSON.parse(a["wb-value"]); } catch { bad(`wb-value is ${JSON.stringify(a["wb-value"])}, which is not JSON`, `write JSON in single quotes: wb-value='{"<field>": <value>}'`); return { gesture: null, problems }; }
  }
  const isRecord = value !== null && typeof value === "object" && !Array.isArray(value);
  if (named.length !== 1) return { gesture: null, problems };
  if ("wb-grip" in a) {
    const index = "wb-index" in a ? Number(a["wb-index"]) : 0;
    if (!Number.isInteger(index) || index < 0 || a["wb-index"]?.trim() === "") { bad(`wb-index is ${JSON.stringify(a["wb-index"])}, not a whole number`, 'write the item\'s index as the snapshot gives it: wb-index="<n>"'); return { gesture: null, problems }; }
    return { gesture: { kind: "grip", node, grip: a["wb-grip"], index, at: atOf(a["wb-at"]) }, problems };
  }
  const event = /** @type {SendEvent} */ (named[0]);
  const name = a[event];
  if (native) {
    if (hasValue && !isRecord) bad("a bound input's wb-value is the record's other fields, an object", `write wb-value='{"<field>": <value>}', or remove it`);
    else if (hasValue && event !== "wb-control") bad(`wb-value on an input bound with ${event}: the input's own value is what it sends`, "remove wb-value");
    return { gesture: { kind: "bind", node, event, name, field: event === "wb-control" ? a["wb-field"] ?? "value" : null, value: hasValue && isRecord ? /** @type {Record<string, unknown>} */ (value) : undefined }, problems };
  }
  if (!hasValue) { bad(`${event} on an element that is no native input sends its wb-value on a click (for a Control, the record), and it has none`, event === "wb-control" ? `add the record: wb-value='{"<field>": <value>}'` : "add the value as JSON: wb-value='<value>'"); return { gesture: null, problems }; }
  if (event === "wb-control" && !isRecord) { bad("a Control is sent a record, an object, and wb-value is not one", `write wb-value='{"<field>": <value>}'`); return { gesture: null, problems }; }
  return { gesture: { kind: "send", node, event, name, value }, problems };
}

/**
 * Every gesture a tree declares, in document order, and every gesture attribute that cannot be read.
 * @param {Array<MarkupNode | string>} nodes @returns {{ gestures: Gesture[], problems: GestureProblem[] }}
 */
export function gesturesOf(nodes) {
  /** @type {Gesture[]} */
  const gestures = [];
  /** @type {GestureProblem[]} */
  const problems = [];
  walkMarkup(nodes, (n) => {
    const r = gestureOf(n);
    if (r.gesture) gestures.push(r.gesture);
    problems.push(...r.problems);
  });
  return { gestures, problems };
}

/** What each sending attribute calls its target in the event's detail. */
const TARGET_KEY = /** @type {const} */ ({ "wb-control": "control", "wb-param": "param", "wb-edit": "to" });

/** @param {SendEvent} event @param {string} name @param {unknown} value @param {string} phase @param {number} [time] */
const detail = (event, name, value, phase, time) => ({ [TARGET_KEY[event]]: name, value, phase, ...(event === "wb-control" && time !== undefined ? { time } : {}) });

/**
 * The detail a click sends. `time` is the DOM event's timeStamp, which only a Control's input is stamped from.
 * @param {Extract<Gesture, { kind: "send" }>} g @param {number} [time]
 */
export const sendDetail = (g, time) => detail(g.event, g.name, g.value, "commit", time);

/**
 * The detail a bound input sends: for a Control, its record (wb-value's fields, then the input's field).
 * @param {Extract<Gesture, { kind: "bind" }>} g @param {unknown} value  the input's value (`inputValue`) @param {"preview" | "commit"} phase @param {number} [time]
 */
export const bindDetail = (g, value, phase, time) => detail(g.event, g.name, g.field === null ? value : { ...g.value, [g.field]: value }, phase, time);

/**
 * A Grip event's detail: the pointer in the view's frame, or, for a cancel (which drops the drag and its preview
 * wherever the pointer is), no point.
 * @param {{ grip: string, index: number }} g @param {number[]} at @param {"preview" | "commit" | "cancel"} phase @param {boolean} [alt]
 */
export const gripDetail = (g, at, phase, alt) => (phase === "cancel" ? { grip: g.grip, index: g.index, phase } : { grip: g.grip, index: g.index, at, phase, ...(alt ? { alt: true } : {}) });

/**
 * A number held to the input's own `min` and `max`, as a range input already holds its own: the host refuses a
 * Control's number outside its declared range and never clamps it, and a number input lets a person type past its
 * max. Anything that is not a number is returned as it is.
 * @template T @param {T} value @param {{ min?: string, max?: string }} el @returns {T}
 */
export function clampInput(value, el) {
  if (typeof value !== "number" || !Number.isFinite(value)) return value;
  const min = el.min === "" || el.min === undefined ? -Infinity : Number(el.min), max = el.max === "" || el.max === undefined ? Infinity : Number(el.max);
  return /** @type {T} */ (Math.min(Number.isNaN(max) ? Infinity : max, Math.max(Number.isNaN(min) ? -Infinity : min, value)));
}

/**
 * A native input's value as the run takes it: a number from a range or a number input, a bool from a checkbox, a
 * string from anything else (a text input, a select, a textarea).
 * @param {{ localName: string, type?: string, value: string, checked?: boolean }} el
 */
export function inputValue(el) {
  const sends = inputSends(el.localName, el.type);
  return sends === "boolean" ? !!el.checked : sends === "number" ? Number(el.value) : el.value;
}

/**
 * The type of the value a native input sends, from its tag and its `type` as the markup writes them (in any letter
 * case, as a browser reads them): the one rule `inputValue` sends by and the render check judges a bound input by.
 * @param {string} tag @param {string | undefined} type @returns {"number" | "boolean" | "string"}
 */
export function inputSends(tag, type) {
  const t = tag.toLowerCase() === "input" ? String(type ?? "text").toLowerCase() : "";
  return t === "checkbox" ? "boolean" : t === "range" || t === "number" ? "number" : "string";
}

/**
 * The pointer in a view's frame, from the box the view fills (kit/API.md's frame rule: `extent.min` at the top left,
 * `extent.max` at the bottom right). A stack mirrors a box whose frame edge flips an axis, and the pointer is then
 * read back the other way. Null for a box with no area.
 * @param {{ left: number, top: number, width: number, height: number }} rect  the element's client box
 * @param {{ min: number[], max: number[] }} extent @param {boolean[]} flip  per axis @param {number} x @param {number} y  the pointer, in client pixels
 * @returns {number[] | null}
 */
export function framePoint(rect, extent, flip, x, y) {
  if (!(rect.width > 0) || !(rect.height > 0)) return null;
  const share = [(x - rect.left) / rect.width, (y - rect.top) / rect.height].map((f, i) => (flip[i] ? 1 - f : f));
  return share.map((f, i) => extent.min[i] + f * (extent.max[i] - extent.min[i]));
}

