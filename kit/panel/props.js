// Which node takes which prop, and what each prop may be.

import { SEND_FIX, SLIDER_FIX, sendFault, sliderSendFault } from "./send.js";
import { MOST, isRecord } from "./values.js";

/** @import { NodeType, PanelNode, Size } from "./panel.js" */

export const COLORS = Object.freeze(["paper", "ink", "dim", "hair", "shade", "accent", "good", "warn", "bad"]);
const TONES = ["accent", "good", "warn", "bad"];
export const EDGES = Object.freeze(/** @type {const} */ (["top", "right", "bottom", "left"]));
const JUSTIFY = ["start", "center", "end", "space_between"];
const ALIGN = ["start", "center", "end"];

const number = (/** @type {unknown} */ v) => typeof v === "number" && Number.isFinite(v);
const pixels = (/** @type {unknown} */ v) => typeof v === "number" && v >= 0 && v <= MOST;
const boolean = (/** @type {unknown} */ v) => typeof v === "boolean";
const oneOf = (/** @type {readonly string[]} */ list) => (/** @type {unknown} */ v) => list.includes(/** @type {string} */ (v));
/** @param {unknown} v @returns {v is Size} */
const size = (v) => pixels(v) || v === "fit" || v === "fill" || (isRecord(v) && Object.keys(v).join() === "fill" && pixels(v.fill) && /** @type {number} */ (v.fill) > 0);

const SIZE_FIX = `use a number of pixels, "fit", "fill" or { fill: <weight> }, no number above ${MOST}`;
const COLOR_FIX = `use one of the color names: ${COLORS.join(", ")}`;
const BOOL_FIX = "use true or false";

/** What a prop must be: a test, and the fix when it fails. @type {Record<string, [(v: unknown) => boolean, string]>} */
const PROPS = {
  width: [size, SIZE_FIX],
  height: [size, SIZE_FIX],
  key: [(v) => typeof v === "string" || number(v), "use a string or a finite number"],
  send: [(v) => sendFault(v) === null, SEND_FIX],
  gap: [pixels, "use a number of pixels, 0 or more"],
  pad: [(v) => pixels(v) || (Array.isArray(v) && v.length === 2 && v.every(pixels)), "use <pixels> or [<top and bottom>, <left and right>]"],
  justifyContent: [oneOf(JUSTIFY), `use one of: ${JUSTIFY.join(", ")}`],
  alignItems: [oneOf(ALIGN), `use one of: ${ALIGN.join(", ")}`],
  background: [oneOf(COLORS), COLOR_FIX],
  color: [oneOf(COLORS), COLOR_FIX],
  line: [(v) => v === true || (Array.isArray(v) ? v : [v]).every((e) => EDGES.includes(e)), `use true, false, an edge or a list of edges: ${EDGES.join(", ")}`],
  scroll: [boolean, BOOL_FIX],
  header: [boolean, BOOL_FIX],
  bold: [boolean, BOOL_FIX],
  wrap: [boolean, BOOL_FIX],
  disabled: [boolean, BOOL_FIX],
  align: [oneOf(ALIGN), `use one of: ${ALIGN.join(", ")}`],
  tone: [oneOf(TONES), `use one of: ${TONES.join(", ")}`],
  columns: [(v) => Array.isArray(v) && v.length > 0 && v.every(size), `use a list of sizes, one for each column; each: ${SIZE_FIX}`],
  maxLines: [(v) => Number.isInteger(v) && /** @type {number} */ (v) >= 1, "use a whole number of lines, 1 or more"],
  min: [number, "use a number"],
  max: [number, "use a number"],
  value: [number, "use a number"],
  step: [(v) => number(v) && /** @type {number} */ (v) > 0, "use a number above 0"],
  labels: [(v) => Array.isArray(v) && v.every((s) => typeof s === "string"), "use a list of strings, one for each child"],
};

const EVERY = ["width", "height", "key", "send"];
const BOX = [...EVERY, "gap", "pad", "justifyContent", "alignItems", "background", "line", "scroll"];
const RANGE = ["min", "max", "value"];
/** @type {Record<NodeType, string[]>} */
export const TAKES = {
  row: BOX,
  col: BOX,
  grid: [...EVERY, "columns", "gap", "pad"],
  gridRow: ["key", "send", "background", "line", "header"],
  tabs: [...EVERY, "labels"],
  text: [...EVERY, "color", "bold", "wrap", "maxLines", "align"],
  button: [...EVERY, "tone", "disabled"],
  slider: [...EVERY, ...RANGE, "step", "disabled"],
  meter: [...EVERY, ...RANGE, "tone"],
  space: EVERY,
};

/** A value as a message quotes it. @param {unknown} v */
export function show(v) {
  if (v === undefined) return "undefined";
  if (typeof v === "function") return "a function";
  if (typeof v === "number") return String(v);
  try {
    return JSON.stringify(v) ?? String(v);
  } catch {
    return "a value that cannot be written as JSON";
  }
}

/** @param {PanelNode} node @param {string} code @param {string} message @param {string} fix */
export const fault = (node, code, message, fix) => node.issues.push({ code, message, fix });

/**
 * Puts on `node` the props that hold, and records the others as mistakes, so the rest still solves.
 * @param {PanelNode} node
 * @param {unknown} props
 */
export function takeProps(node, props) {
  if (props === undefined) return;
  if (!isRecord(props)) {
    fault(node, "G001", `ui.${node.type} got ${show(props)} where its props go`, `pass an object of props first: ui.${node.type}({ <prop>: <value> }, …); {} when it has none`);
    return;
  }
  const taken = /** @type {Record<string, unknown>} */ (node.props);
  for (const [name, value] of Object.entries(props)) {
    if (value === undefined) continue;
    if (!TAKES[node.type].includes(name)) {
      const renamed = name === "fill" && TAKES[node.type].includes("background") ? "the color behind a box is background; fill is a size. " : "";
      fault(node, "G002", `${node.type} has no prop "${name}"`, `${renamed}${node.type} takes ${TAKES[node.type].join(", ")}`);
      continue;
    }
    // `line: <condition>` that does not hold: kept off the node, so nothing that draws has to know of it.
    if (name === "line" && value === false) continue;
    const dragged = name === "send" && node.type === "slider";
    const [ok, fix] = PROPS[name];
    if (dragged ? sliderSendFault(value) === null : ok(value)) {
      taken[name] = value;
    } else if (name === "send") {
      fault(node, "G006", `${dragged ? sliderSendFault(value) : sendFault(value)}: ${show(value)}`, dragged ? SLIDER_FIX : SEND_FIX);
    } else if ((name === "color" || name === "background") && typeof value === "string") {
      fault(node, "G004", `${name} is ${show(value)}, not a color name`, fix);
    } else {
      fault(node, "G003", `${node.type} ${name} cannot be ${show(value)}`, fix);
    }
  }
  const { scroll, height, wrap, maxLines } = node.props;
  if (maxLines !== undefined && maxLines > 1 && !wrap) {
    fault(node, "G003", `text maxLines ${maxLines} without wrap, so there is only one line`, "add wrap: true, or use maxLines: 1");
    delete node.props.maxLines;
  }
  if (scroll && (height === undefined || height === "fit")) {
    fault(node, "G005", "scroll on a box whose height is fit never scrolls", 'give the box height: "fill" or a number of pixels, or remove scroll');
    delete node.props.scroll;
  }
}
