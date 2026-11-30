// Where in a package a run diagnostic is. kit/run says what of a part's runtime it is about (RunDiagnostic's
// `runtime`) and holds no file; the runtime's module is read here, as text, for the file and the line. A line is given
// only where the text shows one: nothing is run, and no stack is read.

import { parseModule, walkNodes } from "../parse/module.js";
import { checkManifest, textOf, MANIFEST_PATH } from "../package/index.js";

/** @typedef {import("../run/codes.js").RunDiagnostic} RunDiagnostic */
/** @typedef {{ file?: string, line?: number }} Place */

/** The name a property or a member is written by, or undefined for a computed one. @param {any} key @param {boolean} computed */
const nameOf = (key, computed) => (key.type === "Literal" ? String(key.value) : computed ? undefined : key.name);

/** An object literal's property of this name. @param {any} object @param {string} name @returns {any} */
const property = (object, name) => (object?.type === "ObjectExpression" ? object.properties.find((/** @type {any} */ p) => p.type === "Property" && nameOf(p.key, p.computed) === name) : undefined);

/**
 * What a runtime module's text shows: the object its `defineRuntime` call is given, and each line that names
 * `events.<port>`, by port. Nothing for a text that does not parse.
 * @param {string} text
 */
function read(text) {
  /** @type {any} */
  let defined;
  /** @type {Map<string, Set<number>>} */
  const events = new Map();
  /** @type {any} */
  let tree;
  try { tree = parseModule(text); } catch { return { defined, events }; }
  walkNodes(tree, (/** @type {any} */ n) => {
    if (n.type === "CallExpression" && n.callee.type === "Identifier" && n.callee.name === "defineRuntime") defined ??= n.arguments[1];
    if (n.type !== "MemberExpression") return;
    const on = n.object.type === "Identifier" ? n.object.name : n.object.type === "MemberExpression" ? nameOf(n.object.property, n.object.computed) : undefined;
    const port = nameOf(n.property, n.computed);
    if (on !== "events" || port === undefined) return;
    events.set(port, (events.get(port) ?? new Set()).add(n.loc.start.line));
  });
  return { defined, events };
}

/**
 * The line a diagnostic is about. "max": the port's entry in the `events` the runtime declares. "push": the one line
 * that names `events.<port>`, or the `step` when several do or none does. A throw or a bad state ("init", "step") has
 * no line: it can come from anywhere the function reaches.
 * @param {ReturnType<typeof read>} source @param {RunDiagnostic} d @returns {number | undefined}
 */
function lineOf(source, d) {
  const [side, port] = (d.port ?? "").split(".");
  if (d.runtime === "max") return property(property(property(source.defined, "events")?.value, side)?.value, port)?.loc.start.line;
  if (d.runtime !== "push") return undefined;
  const lines = [...(source.events.get(port) ?? [])];
  return lines.length === 1 ? lines[0] : property(source.defined, "step")?.loc.start.line;
}

/**
 * Places a run's diagnostics for a loaded workbench: the runtime file of the part's package, under the package's
 * folder, and the line. Nothing for a diagnostic that is about no runtime, and nothing for N015, whose line is in a
 * Kernel of the Program and is named by its message.
 * @param {import("../page/host/load.js").Loaded} loaded @param {Record<string, string>} roots  each package's folder, by name
 * @returns {(d: RunDiagnostic) => Place}
 */
export function placer(loaded, roots) {
  /** @type {Map<string, { file: string, source: ReturnType<typeof read> } | null>} */
  const runtimes = new Map();
  /** @param {string} part */
  const runtimeOf = (part) => {
    const dialect = loaded.composed?.parts.find((/** @type {any} */ p) => p.name === part)?.dialect;
    const pkg = loaded.packages.find((p) => p.name === dialect);
    if (!pkg) return null;
    if (!runtimes.has(pkg.label)) {
      const path = checkManifest(textOf(pkg.files[MANIFEST_PATH]) ?? "").manifest?.entry.runtime;
      runtimes.set(pkg.label, path === undefined ? null : { file: `${roots[pkg.label] ?? pkg.label}/${path}`, source: read(textOf(pkg.files[path] ?? "") ?? "") });
    }
    return runtimes.get(pkg.label) ?? null;
  };
  return (d) => {
    const found = d.runtime && d.part && d.code !== "N015" ? runtimeOf(d.part) : null;
    if (!found) return {};
    const line = lineOf(found.source, d);
    return line === undefined ? { file: found.file } : { file: found.file, line };
  };
}
