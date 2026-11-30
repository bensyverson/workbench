// The upload path: a `blob:` module cannot resolve `./x.js` (the M0 package probe, Safari 27.2), so each module's
// relative and `kit/define` specifiers are replaced by the URL of the module they name, leaves first. The blob
// creation is the host's; this is a pure function over text.

import { diag } from "./codes.js";
import { scanImports, KIT_SPECIFIER } from "./imports.js";
import { isModulePath } from "./paths.js";
import { textOf } from "./content.js";
import { parseModule } from "../parse/module.js";

/** The characters that end a line, as an engine's stack counts lines. */
const BREAKS = /[\n\r\u2028\u2029]/g;
const NOT_BREAKS = /[^\n\r\u2028\u2029]/g;

/**
 * A module's text with each import's specifier replaced and every other piece of its code at the author's line and
 * column: a stack names a builder call by its place, and write-back looks for it there in the author's text. Code
 * after a specifier on its line would be moved along by the URL, so then the imports and re-exports (hoisted: only
 * their order counts) are each left as `;` and blanks, and made after the text.
 * @param {string} text  a module that parses
 * @param {Array<{ start: number, end: number, url: string }>} specifiers  each specifier's offsets inside its quotes
 */
export function replaceSpecifiers(text, specifiers) {
  const last = [...specifiers].sort((a, b) => b.start - a.start);
  /** The text from `from` to `to` with the specifiers in it replaced. @param {number} from @param {number} to */
  const replaced = (from, to) => last.filter((s) => s.start >= from && s.end <= to).reduce((out, s) => out.slice(0, s.start - from) + s.url + out.slice(s.end - from), text.slice(from, to));
  const body = /** @type {any} */ (parseModule(text)).body;
  const declarations = body.filter((/** @type {any} */ s) => s.source);
  const code = body.filter((/** @type {any} */ s) => !s.source && s.type !== "EmptyStatement");
  const moves = declarations.some((/** @type {any} */ d) => {
    BREAKS.lastIndex = d.source.end;
    const lineEnd = BREAKS.exec(text)?.index ?? text.length;
    return code.some((/** @type {any} */ s) => s.start >= d.end && s.start < lineEnd);
  });
  if (!moves) return replaced(0, text.length);
  let out = text;
  for (const d of [...declarations].reverse()) out = `${out.slice(0, d.start)};${out.slice(d.start + 1, d.end).replace(NOT_BREAKS, " ")}${out.slice(d.end)}`;
  return `${out}\n;${declarations.map((/** @type {any} */ d) => replaced(d.start, d.end)).join("\n")}`;
}

/**
 * The package's .js files as modules in dependency order. `modules` is a generator: for each file it calls
 * `urlFor` for the file's dependencies, so the host creates each blob URL (and records it for `urlFor`) before
 * asking for the next module. A cycle or an import a package may not make is a diagnostic, and `modules` is then empty.
 * @param {import("./package.js").PackageFiles} files  a module given as bytes is read as UTF-8 (checkPackage refuses one that is not)
 * @param {(path: string) => string} urlFor  the URL of an already-yielded module
 * @param {string} kitUrl  the URL of kit/define
 * @returns {{ diagnostics: import("./package.js").PackageDiagnostic[], modules: Generator<{ path: string, text: string }> }}
 */
export function rewriteSpecifiers(files, urlFor, kitUrl) {
  const js = Object.keys(files).filter(isModulePath).sort();
  /** @type {Map<string, ReturnType<typeof scanImports>>} */
  const scans = new Map();
  /** @type {import("./package.js").PackageDiagnostic[]} */
  const diagnostics = [];
  for (const p of js) { const s = scanImports(p, textOf(files[p]) ?? "", Object.keys(files)); scans.set(p, s); diagnostics.push(...s.diagnostics); }
  /** @type {string[]} */
  const order = [];
  const done = new Set();
  /** @type {string[]} */
  const stack = [];
  /** @param {string} p */
  const visit = (p) => {
    if (done.has(p)) return;
    const at = stack.indexOf(p);
    if (at >= 0) {
      const cycle = [...stack.slice(at), p];
      diagnostics.push(diag("K009", `${cycle.join(" imports ")}: modules that import each other cannot be given blob: URLs`, `break the cycle: move what ${p} shares into a file neither of them imports each other through`, p));
      done.add(p);
      return;
    }
    stack.push(p);
    for (const i of /** @type {NonNullable<ReturnType<typeof scans.get>>} */ (scans.get(p)).imports) if (i.resolved !== null && i.resolved !== KIT_SPECIFIER && scans.has(i.resolved)) visit(i.resolved);
    stack.pop();
    if (!done.has(p)) { done.add(p); order.push(p); }
  };
  for (const p of js) visit(p);
  if (diagnostics.length) return { diagnostics, modules: (function* () {})() };
  return {
    diagnostics,
    modules: (function* () {
      for (const path of order) {
        const text = textOf(files[path]) ?? "";
        const imports = /** @type {NonNullable<ReturnType<typeof scans.get>>} */ (scans.get(path)).imports;
        const specifiers = imports.map((i) => ({ start: i.start, end: i.end, url: i.resolved === KIT_SPECIFIER ? kitUrl : urlFor(/** @type {string} */ (i.resolved)) }));
        yield { path, text: specifiers.length ? replaceSpecifiers(text, specifiers) : text };
      }
    })(),
  };
}
