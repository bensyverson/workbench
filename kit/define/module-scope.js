// The module scope of a Program file (an example, a workbench file): its lambdas read the file's top-level constants and
// helpers, and only the module's own code can say what those are. The kit has no module loader, so a host appends an
// epilogue to the module's text that exports them (`withScope`), imports it its own way, and builds the BuildOptions
// `.build` takes from that export and the text (`moduleScope`). No Node built-ins: the page host and the define
// trial's checker both use it. What the options mean is README.md's "Module scope".

import { topLevelNames, topLevelBindings, topLevelFunctions, reassignedFunctions, buildTimeNames, buildTimeBindings, ScanError } from "../parse/toplevel.js";

/** @import { BuildOptions } from "./define.js" */

/** The export the epilogue adds: a function returning the file's top-level bindings. */
export const SCOPE_EXPORT = "__moduleScope";

/** A whole string that is one name. */
const IDENT = /^[\p{ID_Start}$_][\p{ID_Continue}$‌‍]*$/u;
/** Words that cannot be read as a name. */
const RESERVED = new Set(["default", "enum", "await", "yield", "let", "static", "implements", "interface", "package", "private", "protected", "public", "arguments", "eval"]);

/**
 * The text with an epilogue that exports its top-level bindings. The epilogue only follows the text, so every line and
 * column of the author's is where it was. A file the scan cannot read is returned as it is: the engine then reports
 * its own syntax error.
 * @param {string} text
 */
export function withScope(text) {
  // A name the module has not bound when the epilogue runs (a `let` still in its TDZ) is left out, not thrown.
  /** @type {string[]} */
  let all;
  try { all = topLevelNames(text); } catch (e) { if (e instanceof ScanError) return text; throw e; }
  const names = all.filter((n) => IDENT.test(n) && !RESERVED.has(n));
  // The epilogue's own local must not shadow a binding it reads.
  let out = "__scope";
  while (names.includes(out)) out += "_";
  const reads = names.map((n) => `try { ${out}.${n} = ${n}; } catch {}`).join(" ");
  // the line break ends a trailing line comment, and the `;` a statement the text left open
  return `${text}\n;export function ${SCOPE_EXPORT}() { const ${out} = {}; ${reads} return ${out}; }\n`;
}

/**
 * Each top-level `const` declaration's initializer text and each function declaration's text, by name: what
 * vouches for a helper. A `let`'s does not, since the binding may be reassigned to an arrow made by other code with
 * the same text. Throws ScanError when the scan misreads the file (a name declared twice, which a module cannot do).
 * @param {string} text
 * @returns {Record<string, string>}
 */
export function helperSources(text) {
  return Object.fromEntries([...topLevelBindings(text).filter((b) => b.keyword === "const"), ...topLevelFunctions(text)].map((b) => [b.name, b.init]));
}

/**
 * Where each helper's text starts in the file, by name (the names `helperSources` gives), with the text itself: a
 * diagnostic about a helper is reported at its own line, and the text says it is the one that was lowered.
 * @param {string} text
 * @returns {Record<string, { src: string, line: number, column: number }>}
 */
export function helperPlaces(text) {
  return Object.fromEntries([...topLevelBindings(text).filter((b) => b.keyword === "const"), ...topLevelFunctions(text)].map((b) => [b.name, { src: b.init, line: b.at.line, column: b.at.column }]));
}

/**
 * The build options for a module imported from `withScope(text)`: its top-level bindings (from the epilogue's
 * export; none when `mod` lacks it), each helper's source, each binding's keyword, the names its text declares
 * only inside build-time code, and the text itself as `file`, on which the builder runs the shadow scan (it knows
 * which lambdas it was handed, so a lambda's own parameter shadows nothing). Throws ScanError when the file's top level cannot be read: no declaration can then
 * vouch for a helper, so a host reports it rather than build with either reading (fail closed).
 * @param {string} text  the module's original text
 * @param {Record<string, any>} mod  the imported module
 * @returns {BuildOptions}
 */
export function moduleScope(text, mod) {
  const sources = helperSources(text);
  const scope = typeof mod[SCOPE_EXPORT] === "function" ? mod[SCOPE_EXPORT]() : {};
  // A function declaration is reassignable, so its text vouches only when no code of the module can rebind it.
  for (const name of reassignedFunctions(text)) delete sources[name];
  const keywords = Object.fromEntries([...topLevelBindings(text).map((b) => [b.name, b.keyword]), ...topLevelFunctions(text).map((f) => [f.name, "function"])]);
  return { scope, sources, places: helperPlaces(text), buildTime: buildTimeNames(text), buildTimeBindings: buildTimeBindings(text), keywords, file: text };
}
