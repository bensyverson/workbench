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

/** A number for CSS, without float noise. @param {number} x */
const num = (x) => String(Number(x.toFixed(6)));

/**
 * A framed view's slot, sized by the host from its frame's extent: the extent's shape, as large as fits the cell it
 * sits in (the cell is a size container, so `cqw` and `cqh` are its width and height). Nothing is measured, and a view
 * need not size itself. Null for a view with no frame or a frame with no 2-D box: its slot is then its whole cell.
 * @param {{ min: number[], max: number[] } | null | undefined} extent
 * @returns {{ aspectRatio: string, width: string } | null}
 */
export function frameSlotStyle(extent) {
  if (!extent || !Array.isArray(extent.min) || !Array.isArray(extent.max) || extent.min.length < 2 || extent.max.length < 2) return null;
  const w = Math.abs(extent.max[0] - extent.min[0]), h = Math.abs(extent.max[1] - extent.min[1]);
  if (!Number.isFinite(w) || !Number.isFinite(h) || w === 0 || h === 0) return null;
  return { aspectRatio: `${num(w)} / ${num(h)}`, width: `min(100cqw, calc(100cqh * ${num(w / h)}))` };
}

/**
 * One cell of a split: its share of the split's box along the split's direction, whatever it holds (basis 0). The
 * shares sum to one, so fractions that sum to less still fill the box.
 * @param {number[]} fractions @param {number} i @returns {{ flex: string }}
 */
export function splitCellStyle(fractions, i) {
  const sum = fractions.reduce((a, b) => a + b, 0);
  return { flex: `${num(sum > 0 ? fractions[i] / sum : 1 / fractions.length)} 1 0%` };
}

/**
 * The generated views a layout places, in the tree's order: the page's own elements that moved into the layout.
 * @param {any} layout  the composed record's `layout`, or null @returns {string[]}
 */
export function placedGenerated(layout) {
  if (!layout) return [];
  if (layout.kind === "generated") return [String(layout.name)];
  return Array.isArray(layout.items) ? layout.items.flatMap(placedGenerated) : [];
}
