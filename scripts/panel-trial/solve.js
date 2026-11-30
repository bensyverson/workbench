// The solver of the layout draft: lays a tree out in a cell and lists what does not fit. Trial code.

import { across, places, tree, upright, widths } from "./layout.js";
import { inspect } from "./problems.js";

/** @typedef {import("./layout.js").Box} Box */
/** @typedef {import("./problems.js").Problem} Problem */

/**
 * Lays a tree out in a cell: the root is a child of a column the size of the cell.
 * @param {import("./ui.js").UiNode} node
 * @param {{ width: number, height: number }} cell
 * @returns {{ root: Box, problems: Problem[] }}
 */
export function solve(node, cell) {
  const root = tree(node, node.type);
  across(root, cell.width);
  widths(root);
  upright(root, cell.height);
  places(root);
  return { root, problems: inspect(root, cell) };
}
