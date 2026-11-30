// The `ui` builder of the layout draft, with its structural mistakes. Trial code.
// A mistake is recorded on the node it was made on, and the bad value is dropped so the rest still solves.

export const COLORS = ["paper", "ink", "dim", "hair", "shade", "accent", "good", "warn", "bad"];
const TONES = ["accent", "good", "warn", "bad"];
const EDGES = ["top", "right", "bottom", "left"];
const JUSTIFY = ["start", "center", "end", "space_between"];
const ALIGN = ["start", "center", "end"];

/** @typedef {number | "fit" | "fill" | { fill: number }} Size */
/** @typedef {"row" | "col" | "grid" | "gridRow" | "tabs" | "text" | "button" | "slider" | "meter" | "space"} NodeType */
/** @typedef {{ code: string, message: string, fix: string }} Issue */
/**
 * @typedef {{
 *   width?: Size, height?: Size, key?: string | number, send?: Record<string, unknown>,
 *   gap?: number, pad?: number | number[], justifyContent?: string, alignItems?: string,
 *   background?: string, line?: true | string | string[], scroll?: boolean,
 *   color?: string, bold?: boolean, wrap?: boolean, align?: string, tone?: string,
 *   maxLines?: number, disabled?: boolean, min?: number, max?: number, value?: number, step?: number,
 *   columns?: Size[], labels?: string[],
 * }} Props
 */

export class UiNode {
  /** @param {NodeType} type */
  constructor(type) {
    this.type = type;
    /** @type {Props} */
    this.props = {};
    /** @type {UiNode[]} */
    this.children = [];
    /** A gridRow's cells by column; null is an empty cell. @type {(UiNode | null)[]} */
    this.cells = [];
    /** A text's string or a button's label. */
    this.text = "";
    /** @type {Issue[]} */
    this.issues = [];
  }
}

const show = (/** @type {unknown} */ v) => (v === undefined ? "undefined" : typeof v === "function" ? "a function" : v instanceof UiNode ? `a ${v.type} node` : JSON.stringify(v) ?? String(v));
const isRecord = (/** @type {unknown} */ v) => typeof v === "object" && v !== null && Object.getPrototypeOf(v) === Object.prototype;
const isNumber = (/** @type {unknown} */ v) => typeof v === "number" && Number.isFinite(v);
const isPixels = (/** @type {unknown} */ v) => typeof v === "number" && Number.isFinite(v) && v >= 0;
/** @param {unknown} v @returns {v is Size} */
const isSize = (v) => isPixels(v) || v === "fit" || v === "fill" || (isRecord(v) && Object.keys(/** @type {object} */ (v)).join() === "fill" && /** @type {{ fill: number }} */ (v).fill > 0);
const isData = (/** @type {unknown} */ v) => {
  if (v === null || typeof v === "string" || typeof v === "boolean") return true;
  if (typeof v === "number") return Number.isFinite(v);
  if (Array.isArray(v)) return v.every(isData);
  return isRecord(v) && Object.values(/** @type {object} */ (v)).every(isData);
};

const SIZE_FIX = 'use a number of pixels, "fit", "fill" or { fill: <weight> }';
const COLOR_FIX = `use one of the color names: ${COLORS.join(", ")}`;

/**
 * What a prop must be: a test, and the fix when it fails.
 * @type {Record<string, [(v: unknown) => boolean, string]>}
 */
const PROPS = {
  width: [isSize, SIZE_FIX],
  height: [isSize, SIZE_FIX],
  key: [(v) => typeof v === "string" || typeof v === "number", "use a string or a number"],
  send: [(v) => sendFault(v) === null, ""],
  gap: [isPixels, "use a number of pixels, 0 or more"],
  pad: [(v) => isPixels(v) || (Array.isArray(v) && v.length === 2 && v.every(isPixels)), "use <pixels> or [<top and bottom>, <left and right>]"],
  justifyContent: [(v) => JUSTIFY.includes(/** @type {string} */ (v)), `use one of: ${JUSTIFY.join(", ")}`],
  alignItems: [(v) => ALIGN.includes(/** @type {string} */ (v)), `use one of: ${ALIGN.join(", ")}`],
  background: [(v) => COLORS.includes(/** @type {string} */ (v)), COLOR_FIX],
  color: [(v) => COLORS.includes(/** @type {string} */ (v)), COLOR_FIX],
  line: [(v) => v === true || (Array.isArray(v) ? v : [v]).every((e) => EDGES.includes(e)), `use true, an edge or a list of edges: ${EDGES.join(", ")}`],
  scroll: [(v) => typeof v === "boolean", "use true or false"],
  bold: [(v) => typeof v === "boolean", "use true or false"],
  wrap: [(v) => typeof v === "boolean", "use true or false"],
  align: [(v) => ALIGN.includes(/** @type {string} */ (v)), `use one of: ${ALIGN.join(", ")}`],
  tone: [(v) => TONES.includes(/** @type {string} */ (v)), `use one of: ${TONES.join(", ")}`],
  columns: [(v) => Array.isArray(v) && v.length > 0 && v.every(isSize), `use a list of sizes, one for each column; each: ${SIZE_FIX}`],
  maxLines: [(v) => Number.isInteger(v) && /** @type {number} */ (v) >= 1, "use a whole number of lines, 1 or more"],
  disabled: [(v) => typeof v === "boolean", "use true or false"],
  min: [isNumber, "use a number"],
  max: [isNumber, "use a number"],
  value: [isNumber, "use a number"],
  step: [(v) => isNumber(v) && /** @type {number} */ (v) > 0, "use a number above 0"],
  labels: [(v) => Array.isArray(v) && v.every((s) => typeof s === "string"), "use a list of strings, one for each child"],
};

const EVERY = ["width", "height", "key", "send"];
const BOX = [...EVERY, "gap", "pad", "justifyContent", "alignItems", "background", "line", "scroll"];
const RANGE = ["min", "max", "value"];
/** @type {Record<NodeType, string[]>} */
const TAKES = {
  row: BOX,
  col: BOX,
  grid: [...EVERY, "columns", "gap", "pad"],
  gridRow: ["key", "send", "background", "line"],
  tabs: [...EVERY, "labels"],
  text: [...EVERY, "color", "bold", "wrap", "maxLines", "align"],
  button: [...EVERY, "tone", "disabled"],
  slider: [...EVERY, ...RANGE, "step", "disabled"],
  meter: [...EVERY, ...RANGE, "tone"],
  space: EVERY,
};

/** The forms of `send`, by the key that names each: its second key, and what the two must be. */
const SENDS = {
  control: { with: "value", needed: true, ok: (/** @type {unknown} */ n, /** @type {unknown} */ v) => typeof n === "string" && isRecord(v) && isData(v) },
  param: { with: "value", needed: true, ok: (/** @type {unknown} */ n, /** @type {unknown} */ v) => typeof n === "string" && v !== undefined && isData(v) },
  edit: { with: "value", needed: true, ok: (/** @type {unknown} */ n, /** @type {unknown} */ v) => typeof n === "string" && n.startsWith("arg.") && v !== undefined && isData(v) },
  act: { with: "with", needed: false, ok: (/** @type {unknown} */ n, /** @type {unknown} */ v) => typeof n === "string" && (v === undefined || isData(v)) },
};
const SEND_FIX = 'use one of { control: "<input>", value: <record> }, { param: "<param>", value: <value> }, { edit: "arg.<address>", value: <value> }, { act: "<action>", with: <data> }';

/** @param {unknown} send @returns {string | null} what is wrong with it */
function sendFault(send) {
  if (!isRecord(send)) return "send is data, a plain object";
  const record = /** @type {Record<string, unknown>} */ (send);
  const kinds = Object.keys(SENDS).filter((k) => k in record);
  if (kinds.length !== 1) return "send names exactly one of control, param, edit or act";
  const kind = /** @type {keyof typeof SENDS} */ (kinds[0]);
  const form = SENDS[kind];
  const extra = Object.keys(record).filter((k) => k !== kind && k !== form.with);
  if (extra.length) return `send has an unknown key "${extra[0]}"`;
  if (form.needed && !(form.with in record)) return `send with ${kind} needs ${form.with}`;
  return form.ok(record[kind], record[form.with]) ? null : `send with ${kind} has a wrong ${kind} or ${form.with}`;
}

const SLIDER_FIX = 'a slider adds the number itself: use { param: "<param>" }, { edit: "arg.<address>" } or { control: "<input>", field: "<field>", value: { <the other fields> } }';

/** What is wrong with a slider's send, which leaves the value out. @param {unknown} send @returns {string | null} */
function sliderSendFault(send) {
  if (!isRecord(send)) return "send is data, a plain object";
  const record = /** @type {Record<string, unknown>} */ (send);
  const kinds = ["control", "param", "edit"].filter((k) => k in record);
  if (kinds.length !== 1) return "a slider's send names exactly one of control, param or edit";
  const [kind] = kinds;
  const allowed = kind === "control" ? ["control", "field", "value"] : [kind];
  const extra = Object.keys(record).filter((k) => !allowed.includes(k));
  if (extra.length) return `a slider's send with ${kind} has no "${extra[0]}"`;
  const name = record[kind];
  if (typeof name !== "string" || (kind === "edit" && !name.startsWith("arg."))) return `a slider's send has a wrong ${kind}`;
  if (kind !== "control") return null;
  const { field = "value", value = {} } = record;
  if (typeof field !== "string" || !isRecord(value) || !isData(value)) return "a slider's send has a wrong field or value";
  return Object.hasOwn(/** @type {object} */ (value), field) ? `value holds "${field}", the field the slider sets` : null;
}

/** @param {UiNode} node @param {string} code @param {string} message @param {string} fix */
const fault = (node, code, message, fix) => node.issues.push({ code, message, fix });

/**
 * @param {UiNode} node
 * @param {unknown} props
 */
function takeProps(node, props) {
  if (props === undefined) return;
  if (!isRecord(props)) {
    fault(node, "L010", `ui.${node.type} got ${show(props)} where its props go`, `pass an object of props first: ui.${node.type}({ <prop>: <value> }, …); {} when it has none`);
    return;
  }
  for (const [name, value] of Object.entries(/** @type {object} */ (props))) {
    if (value === undefined) continue;
    if (!TAKES[node.type].includes(name)) {
      const renamed = name === "fill" && TAKES[node.type].includes("background") ? "the color behind a box is background; fill is a size. " : "";
      fault(node, "L004", `${node.type} has no prop "${name}"`, `${renamed}${node.type} takes ${TAKES[node.type].join(", ")}`);
      continue;
    }
    let [ok, fix] = /** @type {[(v: unknown) => boolean, string]} */ (PROPS[name]);
    const dragged = name === "send" && node.type === "slider";
    if (dragged) ok = (v) => sliderSendFault(v) === null;
    if (ok(value)) {
      /** @type {Record<string, unknown>} */ (node.props)[name] = value;
    } else if (name === "send") {
      fault(node, "L008", `${dragged ? sliderSendFault(value) : sendFault(value)}: ${show(value)}`, dragged ? SLIDER_FIX : SEND_FIX);
    } else if ((name === "color" || name === "background") && typeof value === "string") {
      fault(node, "L006", `${name} is ${show(value)}, not a color name`, fix);
    } else {
      fault(node, "L005", `${node.type} ${name} cannot be ${show(value)}`, fix);
    }
  }
  const { scroll, height, wrap, maxLines } = node.props;
  if (maxLines !== undefined && maxLines > 1 && !wrap) {
    fault(node, "L005", `text maxLines ${maxLines} without wrap, so there is only one line`, "add wrap: true, or use maxLines: 1");
    delete node.props.maxLines;
  }
  if (scroll && (height === undefined || height === "fit")) {
    fault(node, "L007", "scroll on a box whose height is fit never scrolls", 'give the box height: "fill" or a number of pixels, or remove scroll');
    delete node.props.scroll;
  }
}

/** @param {UiNode} node @param {unknown} child @returns {child is UiNode} */
function isChild(node, child) {
  if (child instanceof UiNode) return true;
  const fix = Array.isArray(child) ? "spread the array into the arguments: ...<array>" : "a child is a ui node, or null to leave it out: <condition> ? <node> : null";
  fault(node, "L009", `${node.type} got a child that is ${Array.isArray(child) ? "an array" : show(child)}`, fix);
  return false;
}

/** @param {UiNode} node */
function uniqueKeys(node) {
  const keys = node.children.map((c) => c.props.key).filter((k) => k !== undefined);
  const twice = keys.find((k, i) => keys.indexOf(k) !== i);
  if (twice !== undefined) fault(node, "L013", `two children have the key ${show(twice)}`, "give each child of one box its own key");
}

/** @param {NodeType} type @param {unknown} props @param {unknown[]} children */
function box(type, props, children) {
  const node = new UiNode(type);
  takeProps(node, props);
  for (const child of children) {
    if (child === null || !isChild(node, child)) continue;
    if (child.type === "gridRow") fault(node, "L009", `${type} got a gridRow, which only a grid holds`, "put it in ui.grid({ columns: [<size>, …] }, …), or use ui.row");
    else node.children.push(child);
  }
  uniqueKeys(node);
  return node;
}

/** A slider or a meter: three numbers that must agree. @param {"slider" | "meter"} type @param {unknown} props */
function bar(type, props) {
  const node = new UiNode(type);
  takeProps(node, props);
  const { min, max, value } = node.props;
  const missing = RANGE.filter((name) => /** @type {Record<string, unknown> | undefined} */ (props)?.[name] === undefined);
  if (missing.length) fault(node, "L010", `ui.${type} needs ${missing.join(", ")}`, `pass ui.${type}({ min: <number>, max: <number>, value: <number> })`);
  else if (min !== undefined && max !== undefined && max <= min) fault(node, "L005", `${type} max ${max} is not above min ${min}`, "make max larger than min");
  else if (min !== undefined && max !== undefined && value !== undefined && (value < min || value > max)) {
    fault(node, "L005", `${type} value ${value} is outside ${min} to ${max}`, "keep value from min to max, or widen the range");
  }
  return node;
}

/** @param {"text" | "button"} type @param {unknown} string @param {unknown} props */
function leaf(type, string, props) {
  const node = new UiNode(type);
  takeProps(node, props);
  if (typeof string === "string") node.text = string;
  else {
    fault(node, "L010", `ui.${type} needs a string, got ${show(string)}`, type === "text" ? "pass a string first: ui.text(String(<value>), { <prop>: <value> })" : "pass the label first: ui.button(<string>, { send: <send> })");
  }
  return node;
}

const builders = {
  /** @param {unknown} [props] @param {...unknown} children */
  row: (props, ...children) => box("row", props, children),
  /** @param {unknown} [props] @param {...unknown} children */
  col: (props, ...children) => box("col", props, children),
  /** @param {unknown} props @param {...unknown} rows */
  grid: (props, ...rows) => {
    const node = box("grid", props, []);
    const columns = node.props.columns;
    if (!columns) {
      if (!node.issues.length) fault(node, "L010", "grid needs columns", "pass ui.grid({ columns: [<size>, …] }, <gridRow>, …)");
      return node;
    }
    for (const row of rows) {
      if (row === null) continue;
      if (!(row instanceof UiNode) || row.type !== "gridRow") {
        const what = Array.isArray(row) ? "an array" : show(row);
        fault(node, "L009", `grid got a row that is ${what}`, "each row is ui.gridRow({}, <node>, …), one entry for each column; spread a list of rows: ...<array>");
      } else if (row.cells.length !== columns.length) {
        fault(node, "L009", `grid has ${columns.length} columns and a row of ${row.cells.length}`, "give every gridRow one entry for each column; null leaves a cell empty");
      } else {
        node.children.push(row);
      }
    }
    uniqueKeys(node);
    return node;
  },
  /** @param {unknown} [props] @param {...unknown} cells */
  gridRow: (props, ...cells) => {
    const node = box("gridRow", props, cells);
    node.cells = cells.map((cell) => (cell instanceof UiNode && node.children.includes(cell) ? cell : null));
    return node;
  },
  /** @param {unknown} props @param {...unknown} children */
  tabs: (props, ...children) => {
    const node = box("tabs", props, children);
    const labels = node.props.labels ?? [];
    if (labels.length !== node.children.length) {
      fault(node, "L010", `tabs has ${labels.length} labels and ${node.children.length} children`, "pass one label for each child that is not null");
    }
    return node;
  },
  /** @param {unknown} string @param {unknown} [props] */
  text: (string, props) => leaf("text", string, props),
  /** @param {unknown} label @param {unknown} [props] */
  button: (label, props) => {
    const node = leaf("button", label, props);
    if (!node.props.send && !node.props.disabled && !node.issues.length) fault(node, "L008", "a button needs send, or disabled: true", SEND_FIX);
    return node;
  },
  /** @param {unknown} [props] */
  slider: (props) => {
    const node = bar("slider", props);
    if (!node.props.send && !node.props.disabled && !node.issues.length) fault(node, "L008", "a slider needs send, or disabled: true", SLIDER_FIX);
    return node;
  },
  /** @param {unknown} [props] */
  meter: (props) => bar("meter", props),
  /** @param {unknown} [props] */
  space: (props) => {
    const node = new UiNode("space");
    takeProps(node, props);
    return node;
  },
};

/** The `ui` a panel is given. Asking it for a node the language does not have says which it has. */
export const ui = new Proxy(builders, {
  get(target, name) {
    if (name in target) return target[/** @type {keyof typeof builders} */ (name)];
    throw new Error(`ui has no ${String(name)}; it has ${Object.keys(target).join(", ")}`);
  },
});
