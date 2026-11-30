// A layout: where views go, as a tree of three shapes over view names (project/2026-11-29-view-contract-draft.md,
// "Layout"). `tabs(...)` shows one of its items at a time, `split(direction, fractions, ...)` puts them side by side,
// `stack(...)` puts views in one box, the first at the bottom. A leaf is a view: in a package's UI its own view's name
// or a generated view's; in a workbench file a part's `.view.<view>` handle or a generated view's name. The constructors only
// record; `layoutProblems` judges the shape, and its caller judges each leaf (defineUI: U022; kit/workbench: S405).

import { isHandle, handleText } from "../handles.js";

/** The views the host generates from the declarations, by the name a layout places each with. */
export const GENERATED_VIEWS = Object.freeze(["editor", "diagnostics", "controls", "params", "readouts", "traces", "state", "text"]);
/** A split's directions: its items in a row (left to right) or a column (top to bottom). */
export const DIRECTIONS = Object.freeze(["row", "column"]);

/** What the constructors made, so a look-alike object is not a layout. */
const MADE = new WeakSet();

/**
 * @typedef {{ readonly kind: "tabs", readonly items: readonly unknown[] } | { readonly kind: "split", readonly direction: unknown, readonly fractions: unknown, readonly items: readonly unknown[] } | { readonly kind: "stack", readonly items: readonly unknown[] }} LayoutNode
 */

/** @template {LayoutNode} N @param {N} n @returns {N} */
const made = (n) => { MADE.add(n); return Object.freeze(n); };
/** @param {unknown} v */
const frozen = (v) => (Array.isArray(v) ? Object.freeze([...v]) : v);

/** One of its items at a time, each under a tab. @param {...unknown} items @returns {LayoutNode} */
export const tabs = (...items) => made({ kind: "tabs", items: Object.freeze(items) });
/**
 * Its items side by side: `direction` "row" or "column", `fractions` one relative size per item.
 * @param {unknown} direction @param {unknown} fractions @param {...unknown} items @returns {LayoutNode}
 */
export const split = (direction, fractions, ...items) => made({ kind: "split", direction, fractions: frozen(fractions), items: Object.freeze(items) });
/** Views in one box, the first at the bottom; every other one is placed by its frame's edge to the bottom one's. @param {...unknown} items @returns {LayoutNode} */
export const stack = (...items) => made({ kind: "stack", items: Object.freeze(items) });

/** @param {unknown} v @returns {v is LayoutNode} */
export const isLayout = (v) => v !== null && typeof v === "object" && MADE.has(v);

/** @param {unknown} v */
const show = (v) => { try { return isHandle(v) ? handleText(v) : JSON.stringify(v) ?? String(v); } catch { return typeof v; } };

/**
 * One problem of a layout's shape: where in the tree, what, and the fix.
 * @typedef {{ path: Array<string | number>, message: string, tip: string }} LayoutProblem
 */

/**
 * Judges a layout's shape and hands each leaf to `leaf`: tabs of one or more items; a split of two or more, with a
 * direction and one positive fraction per item; a stack of two or more views (never a layout or a generated view).
 * `leaf(value, path, where)` returns the leaf as its caller keeps it, or null after adding its own problem; `where`
 * says whether the leaf sits in a stack, and at which place.
 * @template L
 * @param {unknown} layout @param {Array<string | number>} at  the path of the layout itself
 * @param {(value: unknown, path: Array<string | number>, where: { stack: number | null }) => L | null} leaf
 * @returns {{ problems: LayoutProblem[], tree: any }}  `tree`: the layout with its leaves as `leaf` gave them (null where one was refused)
 */
export function layoutProblems(layout, at, leaf) {
  /** @type {LayoutProblem[]} */
  const problems = [];
  const add = (/** @type {Array<string | number>} */ path, /** @type {string} */ message, /** @type {string} */ tip) => { problems.push({ path, message, tip }); };
  /** @param {unknown} n @param {Array<string | number>} path @param {number | null} inStack @returns {any} */
  const walk = (n, path, inStack) => {
    if (!isLayout(n)) {
      if (n !== null && typeof n === "object" && !isHandle(n)) { add(path, `${show(n)} is not a layout: a layout is made by tabs, split or stack, over views`, "write tabs(<view>, <view>), split(\"row\", [<fraction>, <fraction>], <view>, <view>) or stack(<view>, <view>)"); return null; }
      return leaf(n, path, { stack: inStack });
    }
    if (inStack !== null) { add(path, `a stack holds views, and item ${inStack} is a ${n.kind}: a stack is one box, its views placed by their frames`, "stack views only; put the stack inside the tabs or the split"); return null; }
    const items = (/** @type {number | null} */ stacked) => n.items.map((item, i) => walk(item, [...path, "items", i], stacked === null ? null : i));
    if (n.kind === "tabs") {
      if (n.items.length === 0) { add(path, "tabs() has no items", "give it one or more views: tabs(<view>, <view>)"); return null; }
      return { kind: "tabs", items: items(null) };
    }
    if (n.kind === "stack") {
      if (n.items.length < 2) { add(path, `stack takes two or more views, the first at the bottom; it was given ${n.items.length === 1 ? "one" : "none"}`, "stack(<view>, <view>), or place the one view by itself"); return null; }
      return { kind: "stack", items: items(0) };
    }
    let ok = true;
    if (!DIRECTIONS.includes(/** @type {string} */ (n.direction))) { add([...path, "direction"], `a split's direction is "row" (side by side) or "column" (one above the other), not ${show(n.direction)}`, 'write split("row", [<fraction>, <fraction>], <view>, <view>)'); ok = false; }
    if (n.items.length < 2) { add(path, `split takes two or more items; it was given ${n.items.length === 1 ? "one" : "none"}`, 'split("row", [<fraction>, <fraction>], <view>, <view>)'); ok = false; }
    const f = n.fractions;
    if (!Array.isArray(f) || f.length !== n.items.length || !f.every((x) => typeof x === "number" && Number.isFinite(x) && x > 0)) {
      add([...path, "fractions"], `a split's fractions are one positive number per item (${n.items.length} here), each item's share of the space, not ${show(f)}`, `write [${n.items.map(() => "<fraction>").join(", ")}]`);
      ok = false;
    }
    const kids = items(null);
    return ok ? { kind: "split", direction: n.direction, fractions: [.../** @type {number[]} */ (f)], items: kids } : null;
  };
  const tree = walk(layout, at, null);
  return { problems, tree };
}
