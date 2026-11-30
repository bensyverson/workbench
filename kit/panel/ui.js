// The `ui` a panel's `layout` is given: it makes nodes, and records on each the structural mistakes made in making it.

import * as pieces from "./pieces.js";
import { SEND_FIX, SLIDER_FIX } from "./send.js";
import { fault, show, takeProps } from "./props.js";

/** @import { GivenProps, Issue, NodeType, PanelNode, Props, SendSite } from "./panel.js" */

class Node {
  /** @param {NodeType} type */
  constructor(type) {
    this.type = type;
    /** @type {Props} */
    this.props = {};
    /** @type {PanelNode[]} */
    this.children = [];
    /** @type {(PanelNode | null)[]} */
    this.cells = [];
    this.text = "";
    /** @type {Issue[]} */
    this.issues = [];
  }

  /**
   * Each child once: a gridRow's by column, which says where its empty cells are, any other node's in order. Writing
   * both lists would double the text with each grid inside a grid.
   */
  toJSON() {
    const { children, cells, ...rest } = this;
    return this.type === "gridRow" ? { ...rest, cells } : { ...rest, children };
  }
}

/** @param {unknown} value @returns {value is PanelNode} */
export const isPanelNode = (value) => value instanceof Node;

/** @param {unknown} v */
const named = (v) => (v instanceof Node ? `a ${v.type} node` : Array.isArray(v) ? "an array" : show(v));

/**
 * The most boxes one inside another: far past any panel, and far short of what overflows the stack here or in
 * `JSON.stringify`. No deeper tree is ever made, so nothing that walks one has to guard itself.
 */
const DEEPEST = 200;
/** How many boxes deep each node is, itself counted; a node not here is 1. @type {WeakMap<PanelNode, number>} */
const depths = new WeakMap();

/** @param {PanelNode} node @param {PanelNode} child */
function adopt(node, child) {
  node.children.push(child);
  depths.set(node, Math.max(depths.get(node) ?? 1, 1 + (depths.get(child) ?? 1)));
}

/** What stands where a child would have made the tree too deep, holding the mistake. @param {PanelNode} child */
function leftOut(child) {
  const cut = new Node("text");
  cut.text = "…";
  fault(cut, "G009", `a ${child.type} that makes the panel more than ${DEEPEST} boxes deep is left out, with all it holds`, `keep a panel to ${DEEPEST} boxes one inside another: give the items of a list to one box (...<array>), not each to a box inside the last`);
  return cut;
}

/** @param {PanelNode} node */
function uniqueKeys(node) {
  const keys = node.children.map((c) => c.props.key).filter((k) => k !== undefined);
  const twice = keys.find((k, i) => keys.indexOf(k) !== i);
  if (twice !== undefined) fault(node, "G008", `two children have the key ${show(twice)}`, "give each child of one box its own key");
}

/** @param {NodeType} type @param {unknown} props @param {unknown[]} children */
function box(type, props, children) {
  const node = new Node(type);
  takeProps(node, props);
  // A gridRow has a grid over it yet, so it stops one short.
  const room = DEEPEST - (type === "gridRow" ? 2 : 1);
  const placed = children.map((child) => {
    if (child === null) return null;
    if (!isPanelNode(child)) {
      const fix = Array.isArray(child) ? "spread the array into the arguments: ...<array>" : "a child is a ui node, or null to leave it out: <condition> ? <node> : null";
      fault(node, "G007", `${type} got a child that is ${named(child)}`, fix);
    } else if (child.type === "gridRow") {
      fault(node, "G007", `${type} got a gridRow, which only a grid holds`, "put it in ui.grid({ columns: [<size>, …] }, …), or use ui.row");
    } else {
      const kept = (depths.get(child) ?? 1) > room ? leftOut(child) : child;
      adopt(node, kept);
      return kept;
    }
    return null;
  });
  if (type === "gridRow") node.cells = placed;
  uniqueKeys(node);
  return node;
}

/** @param {unknown} props @param {unknown[]} rows */
function grid(props, rows) {
  const node = box("grid", props, []);
  const columns = node.props.columns;
  if (!columns) {
    if (!node.issues.length) fault(node, "G001", "grid needs columns", "pass ui.grid({ columns: [<size>, …] }, <gridRow>, …)");
    return node;
  }
  let scrolling = false;
  for (const row of rows) {
    if (row === null) continue;
    if (!isPanelNode(row) || row.type !== "gridRow") {
      fault(node, "G007", `grid got a row that is ${named(row)}`, "each row is ui.gridRow({}, <node>, …), one entry for each column; spread a list of rows: ...<array>");
    } else if (row.cells.length !== columns.length) {
      fault(node, "G007", `grid has ${columns.length} columns and a row of ${row.cells.length}`, "give every gridRow one entry for each column; null leaves a cell empty");
    } else {
      if (row.props.header && scrolling) fault(node, "G007", "a header row comes after a row that is not one", "put the rows with header: true first");
      scrolling ||= !row.props.header;
      adopt(node, row);
    }
  }
  uniqueKeys(node);
  return node;
}

/** A slider or a meter: three numbers that must agree. @param {"slider" | "meter"} type @param {unknown} props */
function bar(type, props) {
  const node = new Node(type);
  takeProps(node, props);
  const { min, max, value } = node.props;
  const given = /** @type {Record<string, unknown>} */ (props ?? {});
  const missing = ["min", "max", "value"].filter((name) => given[name] === undefined);
  if (missing.length) fault(node, "G001", `ui.${type} needs ${missing.join(", ")}`, `pass ui.${type}({ min: <number>, max: <number>, value: <number> })`);
  else if (min !== undefined && max !== undefined && max <= min) fault(node, "G003", `${type} max ${max} is not above min ${min}`, "make max larger than min");
  else if (min !== undefined && max !== undefined && value !== undefined && (value < min || value > max)) {
    fault(node, "G003", `${type} value ${value} is outside ${min} to ${max}`, "keep value from min to max, or widen the range");
  }
  return node;
}

/** @param {"text" | "button"} type @param {unknown} string @param {unknown} props */
function leaf(type, string, props) {
  const node = new Node(type);
  takeProps(node, props);
  if (typeof string === "string") node.text = string;
  else {
    const fix = type === "text" ? "pass a string first: ui.text(String(<value>), { <prop>: <value> })" : "pass the label first: ui.button(<string>, { send: <send> })";
    fault(node, "G001", `ui.${type} needs a string, got ${named(string)}`, fix);
  }
  return node;
}

const builders = {
  /** @param {GivenProps} [props] @param {...(PanelNode | null)} children @returns {PanelNode} */
  row: (props, ...children) => box("row", props, children),
  /** @param {GivenProps} [props] @param {...(PanelNode | null)} children @returns {PanelNode} */
  col: (props, ...children) => box("col", props, children),
  /** @param {GivenProps} props @param {...(PanelNode | null)} rows @returns {PanelNode} */
  grid: (props, ...rows) => grid(props, rows),
  /** @param {GivenProps} [props] @param {...(PanelNode | null)} cells @returns {PanelNode} */
  gridRow: (props, ...cells) => box("gridRow", props, cells),
  /** @param {GivenProps} props @param {...(PanelNode | null)} children @returns {PanelNode} */
  tabs: (props, ...children) => {
    const node = box("tabs", props, children);
    const labels = node.props.labels ?? [];
    if (labels.length !== node.children.length) fault(node, "G001", `tabs has ${labels.length} labels and ${node.children.length} children`, "pass one label for each child that is not null");
    return node;
  },
  /** @param {string} string @param {GivenProps} [props] @returns {PanelNode} */
  text: (string, props) => leaf("text", string, props),
  /** @param {string} label @param {GivenProps} [props] @returns {PanelNode} */
  button: (label, props) => {
    const node = leaf("button", label, props);
    if (!node.props.send && !node.props.disabled && !node.issues.length) fault(node, "G006", "a button needs send, or disabled: true", SEND_FIX);
    return node;
  },
  /** @param {GivenProps} [props] @returns {PanelNode} */
  slider: (props) => {
    const node = bar("slider", props);
    if (!node.props.send && !node.props.disabled && !node.issues.length) fault(node, "G006", "a slider needs send, or disabled: true", SLIDER_FIX);
    return node;
  },
  /** @param {GivenProps} [props] @returns {PanelNode} */
  meter: (props) => bar("meter", props),
  /** @param {GivenProps} [props] @returns {PanelNode} */
  space: (props) => {
    const node = new Node("space");
    takeProps(node, props);
    return node;
  },
};

/** The kit's pieces with `ui` already given (pieces.js is their source). */
const piece = Object.freeze({
  /** @param {string} title @param {{ note?: string | number }} [options] */
  heading: (title, options) => pieces.heading(ui, title, options),
  /** @param {string | number} label @param {{ tone?: import("./panel.js").Tone }} [options] */
  badge: (label, options) => pieces.badge(ui, label, options),
  /** @param {string} label @param {import("./pieces.js").Content} value @param {GivenProps} [props] */
  field: (label, value, props) => pieces.field(ui, label, value, props),
  /** @param {string} message */
  empty: (message) => pieces.empty(ui, message),
  /**
   * @template T
   * @param {T[]} items
   * @param {(item: T, index: number) => PanelNode | null} item
   * @param {{ empty?: string, gap?: number }} [options]
   */
  list: (items, item, options) => pieces.list(ui, items, item, options),
  /**
   * @template T
   * @param {import("./pieces.js").Column[]} columns
   * @param {T[]} items
   * @param {(item: T, index: number) => { cells: import("./pieces.js").Content[] } & GivenProps} row
   * @param {{ empty?: string }} [options]
   */
  table: (columns, items, row, options) => pieces.table(ui, columns, items, row, options),
});

/** @typedef {typeof builders & { piece: typeof piece }} Ui */

/** The `ui` a panel is given. Asking it for a node the language does not have says which it has. @type {Ui} */
export const ui = new Proxy(Object.freeze({ ...builders, piece }), {
  get(target, name) {
    if (Object.hasOwn(target, name)) return target[/** @type {keyof Ui} */ (name)];
    if (typeof name === "symbol") return undefined;
    throw new Error(`ui has no ${name}; it has ${Object.keys(builders).join(", ")}, and the pieces on ui.piece`);
  },
});

/**
 * Every send of a tree, a disabled node's included, each with the path a solved box has.
 * @param {PanelNode} root
 * @returns {SendSite[]}
 */
export function sendsOf(root) {
  /** @type {SendSite[]} */
  const out = [];
  /** @param {PanelNode} node @param {string} path */
  const walk = (node, path) => {
    const { send, disabled = false, min = 0, max = 0, step } = node.props;
    if (send) {
      const range = node.type === "slider" ? { range: { min, max, ...(step === undefined ? {} : { step }) } } : {};
      out.push({ path, type: node.type, send, disabled, ...range });
    }
    for (const [child, at] of childrenOf(node, path)) walk(child, at);
  };
  walk(root, root.type);
  return out;
}

/**
 * A node's children with their paths. A gridRow's cell is named by its column, so an index counts empty cells too.
 * @param {PanelNode} node
 * @param {string} path
 * @returns {[PanelNode, string, number][]} child, path, index
 */
export function childrenOf(node, path) {
  const list = node.type === "gridRow" ? node.cells : node.children;
  return list.flatMap((child, i) => (child ? [/** @type {[PanelNode, string, number]} */ ([child, `${path}/${child.type}[${i}]`, i])] : []));
}
