// A layout as the page draws it (project/2026-11-29-view-contract-draft.md, "Layout"), the parts with no DOM: a
// stacked view's CSS from its placement (kit/compose's stackPlan), and the label a tab shows for a node.

/** A fraction as a CSS percentage, without float noise. @param {number} x */
const pct = (x) => `${Number((x * 100).toFixed(6))}%`;

/**
 * A stacked view's CSS in its stack's box: its size as a share of the box, and one transform that moves its corner to
 * its place (a translate in percent of its own size) and mirrors it on an axis its frame edge flips. In percent
 * throughout, so it holds at any box size and any device pixel ratio with nothing measured.
 * @param {import("../../compose/layout.js").Placement} p
 * @returns {{ width: string, height: string, transform: string }}
 */
export function stackStyle(p) {
  const move = (/** @type {number} */ at, /** @type {number} */ size) => pct(size === 0 ? 0 : at / size);
  return { width: pct(p.width), height: pct(p.height), transform: `translate(${move(p.left, p.width)}, ${move(p.top, p.height)}) scale(${p.flip[0] ? -1 : 1}, ${p.flip[1] ? -1 : 1})` };
}

/**
 * What a tab shows for a layout node: a view's label, a generated view's name, a stack's views joined, else its first
 * item's label (and that there is more).
 * @param {any} node @returns {string}
 */
export function labelOf(node) {
  if (!node) return "";
  if (node.kind === "view") return String(node.label);
  if (node.kind === "generated") return String(node.name);
  if (node.kind === "stack") return node.items.map(labelOf).join(" + ");
  return `${labelOf(node.items[0])}${node.items.length > 1 ? " …" : ""}`;
}
