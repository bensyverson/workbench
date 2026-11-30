// What a hand-in may not declare: the kit's retired picture path (a Draw port, a glue's layer, a UI's stage, a tile's
// `place`). Read from a file's syntax tree, so a comment, a label or an ordinary name that uses the same word passes.
// The kit refuses each of these itself when it loads; these codes say that the hand-in declares one, whatever else
// the load says. A declaration reached through a variable is left to the kit's own refusal.

import { parseModule, walkNodes } from "../../../kit/parse/module.js";

/** @typedef {{ code: string, message: string, fix: string, line: number }} Retired */

const FIX = Object.freeze({
  T120: "give the port a value or Event seam for the data, and show it in a view your UI declares (docs/kit/API.md, \"Views\")",
  T121: "show one part, or a layout of views (docs/kit/compose/README.md, \"Layout\")",
  T122: "remove it, and declare the picture as a view (docs/kit/API.md, \"Views\")",
  T123: "remove it; a layout positions views (docs/kit/API.md, \"Views\", layout)",
});
const SAYS = Object.freeze({
  T120: "a port declares a picture (a Draw seam)",
  T121: "the glue composes a layer of outputs",
  T122: "the UI declares a stage",
  T123: "a tile declares its place",
});

/** The start of a seam text that is the retired picture seam, wherever it is written. */
const PICTURE_SEAM = /^\s*(?:(?:list|opt)\(\s*)?Draw\s*</;
/** What a stage object held, for one not written straight into defineUI's argument. */
const STAGE_KEYS = Object.freeze(["element", "module", "draw", "pointer"]);

/** The name of a property's key, or null (a computed key). @param {any} p */
const keyOf = (p) => (p.type !== "Property" || p.computed ? null : p.key.type === "Identifier" ? p.key.name : String(p.key.value));
/** An object expression's property by key. @param {any} node @param {string} key */
const prop = (node, key) => (node?.type === "ObjectExpression" ? node.properties.find((/** @type {any} */ p) => keyOf(p) === key) : undefined);
/** A string literal's or template's leading text, or null. @param {any} node */
const textOf = (node) => (node?.type === "Literal" && typeof node.value === "string" ? node.value : node?.type === "TemplateLiteral" ? node.quasis[0]?.value.cooked ?? null : null);
/** Whether an expression reads `<x>.out.<name>`. @param {any} n */
const isOutput = (n) => n?.type === "MemberExpression" && n.object?.type === "MemberExpression" && n.object.property?.name === "out";

/**
 * The retired declarations of one file, at most one per code (its first).
 * @param {string} path  as the leg's folder names it @param {string} text @param {{ glue: boolean }} options  `glue`: the file is workbench.js, where a layer would be
 * @returns {Array<Retired & { file: string }>}
 */
export function retiredIn(path, text, { glue }) {
  /** @type {any} */
  let tree;
  try { tree = parseModule(text); } catch { return []; }
  /** @type {Map<string, number>} */
  const found = new Map();
  const hit = (/** @type {keyof typeof SAYS} */ code, /** @type {any} */ n) => { const line = n.loc?.start.line ?? 1; if (!found.has(code) || line < /** @type {number} */ (found.get(code))) found.set(code, line); };
  walkNodes(tree, (/** @type {any} */ n) => {
    if ((n.type === "Literal" || n.type === "TemplateLiteral") && PICTURE_SEAM.test(textOf(n) ?? "")) hit("T120", n);
    if (n.type === "Property") {
      const key = keyOf(n);
      if (key === "seam" && /^\s*Draw\b/.test(textOf(n.value) ?? "")) hit("T120", n);
      if (key === "stage" && STAGE_KEYS.some((k) => prop(n.value, k))) hit("T122", n);
      if (key === "tiles" && n.value.type === "ObjectExpression") for (const tile of n.value.properties) { const at = prop(tile.value, "place"); if (at) hit("T123", at); }
    }
    if (n.type === "CallExpression") {
      if (n.callee.name === "defineUI") { const at = prop(n.arguments[1], "stage"); if (at) hit("T122", at); }
      if (glue && n.callee.name === "layer") hit("T121", n);
      if (glue && n.callee.type === "MemberExpression" && n.callee.property?.name === "show" && n.arguments.filter(isOutput).length > 1) hit("T121", n);
    }
    if (glue && n.type === "ImportSpecifier" && n.imported?.name === "layer") hit("T121", n);
  });
  return [...found].sort().map(([code, line]) => ({ code, file: path, line, message: SAYS[/** @type {keyof typeof SAYS} */ (code)], fix: FIX[/** @type {keyof typeof FIX} */ (code)] }));
}
