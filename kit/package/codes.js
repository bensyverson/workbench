// The package module's codes: K… is a Dialect package refused (its manifest, its files, its imports or what its
// entry modules export). Each diagnostic carries a message and a fix.

/** Each code and what it means; the tests check that every one is exercised. Retired, its number not reused: K019 (a picture file's size), which went with the Dialect's pictures (2026-11-29). */
export const PACKAGE_CODES = Object.freeze({
  K001: "No wb-package.json, or one that is not a JSON object",
  K002: "A manifest field that is missing, unknown or the wrong shape (a glob, a path that is not a normalized relative path or names a dotfile, a module path that does not end in .js, a bad name (page, the built-in page's, among them), version, kit, license expression, hash, refusal code or origin entry, a module that is both an example and a refusal)",
  K003: "A package written for another Definition API version than the kit's",
  K004: "A file the manifest names (in files, entry, lib, foreign, modules, examples or refusals) that the package does not hold, or a declared license with no LICENSE in files",
  K005: "A file in the package that the manifest's files does not list",
  K006: "A file whose hash is not the one the manifest lists: it changed after the package was hashed",
  K007: "An import other than \"kit/define\" or an existing .js file of the package: a bare name, a built-in, a URL, a missing or outside file, any dynamic import expression, or a module that does not parse",
  K008: "An entry module that does not export exactly one definition of its kind, or definitions that do not fit: the Dialect's name is not the package's, the Grammar is not built on the Dialect, the UI or the Runtime not on the Grammar",
  K009: "Modules that import each other in a cycle, so no order of blob: URLs can resolve them",
  K010: "A bundle that is not { \"format\": \"wb-bundle\", \"files\": { path: text } }",
  K011: "An entry, example or refusal module that failed to import",
  K012: "An example that is refused when built or lowered, or an example or refusal module whose default export is not a function of the params that builds a Program",
  K013: "A refusal that is accepted: its Program builds and lowers clean",
  K014: "A refusal that is refused with a different code than the manifest gives",
  K015: "A trusted module the UI names (a custom element's, a render view's file or an action's) that the manifest's modules does not list",
  K016: "A module the manifest's modules lists that no custom element, render view or action in the UI names",
  K017: "A data file the Dialect names in files that is not a normalized path to a data file, or that the package does not hold and the manifest's files does not list",
  K018: "A data file that does not decode as its kind: a text, csv or json file that is not UTF-8, a json file that does not parse",
  K020: "A manifest test (checkTests) that names what the Dialect lacks or has of another kind: an in that is not an Event input, an events that is not an Event output, an output that is not a value output, a state path whose fields the state lacks",
  K021: "A manifest test's input record that does not fit its input's seam: a field missing that has no default, an unknown field, a value of the wrong type, a point not of its frame's dimensions",
  K022: "A custom element's module that imports, itself or through what it imports, the package's grammar, UI or runtime module",
});

/**
 * One refusal. `file` and `line` are present when the problem is in a file of the package.
 * @param {keyof typeof PACKAGE_CODES} code @param {string} message @param {string} fix @param {string} [file] @param {number} [line]
 * @returns {import("./package.js").PackageDiagnostic}
 */
export function diag(code, message, fix, file, line) {
  return { code, severity: "error", message, fix, ...(file !== undefined ? { file } : {}), ...(line !== undefined ? { line } : {}) };
}
