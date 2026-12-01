// What the integrator reads in a tool leg's hand-in, counted from the text alone; never shown to the leg: how the
// tool was imported, what it declared, which previews its panels name, and how the studio file uses it.

import { readFileSync } from "node:fs";
import { posix } from "node:path";
import { parseModule, walkNodes } from "../../kit/parse/module.js";

/**
 * `imported`: how workbench.js imports the package. `placed`: it names `<name>.view.…`. `handedToPart`: the imported
 * name is the argument of a `.part(…)`. A list is null where the text does not state it as a literal.
 * @typedef {{ view: string, panel: string | null, previews: string[] | null }} View
 * @typedef {{ folder: string, entry: string[] | null, imported: "named" | "default" | "namespace" | "none", placed: boolean, handedToPart: boolean, reads: string[] | null, acts: string[] | null, views: View[] }} Package
 * @typedef {{ givenLinesKept: boolean, packages: Package[] }} Observed
 */

/** @param {string} text @returns {any} */
function parsed(text) {
  try { return parseModule(text); } catch { return null; }
}

/** @param {any} tree @param {(n: any) => boolean} wanted @returns {any[]} */
function all(tree, wanted) {
  /** @type {any[]} */
  const found = [];
  if (tree) walkNodes(tree, (/** @type {any} */ n) => { if (wanted(n)) found.push(n); });
  return found;
}

/** @param {any} object @param {string} key @returns {any} */
const prop = (object, key) => object?.properties?.find((/** @type {any} */ p) => (p.key?.name ?? p.key?.value) === key)?.value;
/** @param {any} node @returns {string[] | null} */
const strings = (node) => (!node ? [] : node.type === "ArrayExpression" && node.elements.every((/** @type {any} */ e) => typeof e?.value === "string") ? node.elements.map((/** @type {any} */ e) => e.value) : null);
/** @param {any} object @returns {string[]} */
const keys = (object) => (object?.properties ?? []).map((/** @type {any} */ p) => p.key?.name ?? p.key?.value).filter(Boolean);

/** The keys of a panel module's `previews`, or null where it exports none. @param {string | undefined} text */
function previewsOf(text) {
  for (const e of all(parsed(text ?? ""), (n) => n.type === "ExportNamedDeclaration")) {
    for (const d of e.declaration?.declarations ?? []) if (d.id?.name === "previews") return keys(d.init);
  }
  return null;
}

/** @param {string} folder @param {Record<string, string>} files @param {any} workbench @returns {Package} */
function packageOf(folder, files, workbench) {
  let entry = null;
  try { entry = Object.keys(JSON.parse(files[`${folder}/wb-package.json`]).entry); } catch { /* unreadable: null */ }
  let decl;
  for (const [path, text] of Object.entries(files)) {
    if (!path.startsWith(`${folder}/`) || !path.endsWith(".js")) continue;
    const call = all(parsed(text), (n) => n.type === "CallExpression" && n.callee.name === "defineTool")[0];
    if (call) decl = call.arguments[1];
  }
  const specifiers = all(workbench, (n) => n.type === "ImportDeclaration" && n.source.value === folder).flatMap((n) => n.specifiers);
  const [first] = specifiers;
  const local = first?.local?.name;
  const views = (prop(decl, "views")?.properties ?? []).map((/** @type {any} */ p) => {
    const panel = prop(p.value, "panel")?.value ?? null;
    return { view: p.key.name ?? p.key.value, panel, previews: panel === null ? null : previewsOf(files[posix.join(folder, panel)]) };
  });
  return {
    folder,
    entry,
    imported: !first ? "none" : first.type === "ImportDefaultSpecifier" ? "default" : first.type === "ImportNamespaceSpecifier" ? "namespace" : "named",
    placed: all(workbench, (n) => n.type === "MemberExpression" && n.property.name === "view" && n.object.name === local).length > 0,
    handedToPart: all(workbench, (n) => n.type === "CallExpression" && n.callee.property?.name === "part" && n.arguments.some((/** @type {any} */ a) => a.name === local)).length > 0,
    reads: decl ? strings(prop(decl, "reads")) : null,
    acts: decl ? strings(prop(decl, "acts")) : null,
    views,
  };
}

/** @param {Record<string, string>} files  the leg's files by path @returns {Observed} */
export function observe(files) {
  const text = files["workbench.js"] ?? "";
  const given = readFileSync(new URL("given/workbench.js", import.meta.url), "utf8");
  const kept = new Set(text.split("\n").map((l) => l.trim()));
  const folders = Object.keys(files).filter((f) => f.split("/").length === 2 && f.endsWith("/wb-package.json")).map((f) => f.split("/")[0]).sort();
  const workbench = parsed(text);
  return {
    givenLinesKept: given.split("\n").every((l) => kept.has(l.trim())),
    packages: folders.map((f) => packageOf(f, files, workbench)),
  };
}
