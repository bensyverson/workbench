// What the integrator reads in a built leg's hand-in, counted; never shown to the leg. The paper check's counts
// (which judge nothing here), and the third argument of each `.edge`: the word, or "object".

import { basename } from "node:path";
import { parseModule, walkNodes } from "../../../kit/parse/module.js";
import { checkHandIn } from "../check.js";

/** @param {string} text @returns {string[]} one per `.edge` call, in the order of the text */
function edgesOf(text) {
  /** @type {any} */
  let tree;
  try { tree = parseModule(text); } catch { return []; }
  /** @type {any[]} */
  const calls = [];
  walkNodes(tree, (/** @type {any} */ n) => { if (n.type === "CallExpression" && n.callee.type === "MemberExpression" && n.callee.property.name === "edge") calls.push(n); });
  return calls.sort((a, b) => a.callee.property.start - b.callee.property.start).map((c) => {
    const how = c.arguments[2];
    return how?.type === "Literal" && typeof how.value === "string" ? how.value : how?.type === "ObjectExpression" ? "object" : "other";
  });
}

/**
 * @param {"studio" | "press" | "gauge"} task @param {Record<string, string>} files  the leg's files by path
 * @returns {import("../check.js").Observed & { edges?: string[] }}
 */
export function observe(task, files) {
  const flat = Object.fromEntries(Object.entries(files).map(([path, text]) => [basename(path), text]));
  const { observed } = checkHandIn(task, flat, { defineNames: [] });
  return task === "gauge" ? observed : { ...observed, edges: edgesOf(files["workbench.js"] ?? "") };
}
