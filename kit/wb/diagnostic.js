// One diagnostic as a report holds it, whichever module of the kit said it, with the row it prints as.

/**
 * @typedef {object} Diagnostic
 * @property {string} code
 * @property {"error" | "warning"} severity
 * @property {string} source  who said it: "package <name>", "file" (the workbench file: its imports, its top level and S301), "composition", "run" or "page"
 * @property {string} message
 * @property {string} [fix]
 * @property {string} [file]
 * @property {number} [line]
 * @property {string} [part]
 * @property {string} [port]  the port of the part concerned, `<side>.<port>` (a member's, its family)
 * @property {string} [member]  the family member concerned; for N018, the name pushed to that is none
 * @property {string} [view]  `<part>.view.<view>`
 * @property {string | null} [T]  the instant, as rational text; null is before the first
 * @property {string} text  the row, or rows, `format` prints for it
 */

/** A module the loader made is not a file anyone can open, and its URL holds the whole module. @param {string} s */
const noModuleURLs = (s) => s.replace(/\b(?:data:text\/javascript|blob:)[^\s'")]*/g, "<module>");

/** Where a diagnostic is, as the head of its row. @param {Omit<Diagnostic, "text">} d */
const place = (d) => (d.file ? `${d.file}${d.line ? `:${d.line}` : ""}: ` : "");

/** The row: place, code, part (or the member's address) and instant for what a run or a page said, message, and the remedy under it. @param {Omit<Diagnostic, "text">} d */
function row(d) {
  const ran = d.source === "run" || d.source === "page";
  const part = ran && d.part ? ` ${d.part}${d.member === undefined ? "" : `.${d.port}.${d.member}`}` : "";
  // before the first instant only an error is an init's: a warning there is about the composition
  const at = !ran || d.T === undefined ? "" : d.T === null ? (d.part && d.severity === "error" ? " at init" : "") : ` at T=${d.T}`;
  const head = `${place(d)}${d.severity === "warning" ? "warning " : ""}${d.code}${part}${at}${part || at ? ":" : ""}`;
  return `${head} ${d.message}${d.fix ? `\n  fix: ${d.fix}` : ""}`;
}

/**
 * @param {Omit<Diagnostic, "text">} given  fields that are undefined are left out
 * @param {string} [printed]  the kit's own printed form, when it says more than a row (a wire's two ends)
 * @returns {Diagnostic}
 */
export function diagnostic(given, printed) {
  const d = /** @type {Omit<Diagnostic, "text">} */ (Object.fromEntries(Object.entries(given).filter(([, v]) => v !== undefined)));
  d.message = noModuleURLs(d.message);
  if (d.fix) d.fix = noModuleURLs(d.fix);
  const text = printed === undefined ? row(d) : noModuleURLs(printed);
  return { ...d, text: printed !== undefined && d.severity === "warning" ? `warning: ${text}` : text };
}

/**
 * A loader's file as one that opens from where the face runs: under its package's folder. A package's own diagnostic
 * names a path in the package; one made in a package's module while composing names it `<package>/<path>`, or, in a
 * preset of that package, by the path alone (kit/page/host's text-file.js). The Program's own text keeps its name.
 * @param {import("../page/host/load.js").HostDiagnostic} d @param {Record<string, string>} roots
 * @param {Pick<import("../page/host/load.js").Loaded, "packages" | "program" | "sourceName">} loaded
 * @returns {string | undefined}
 */
function fileOf(d, roots, loaded) {
  const file = d.file;
  if (!file || file.startsWith("data:") || file.startsWith("blob:")) return undefined;
  /** @param {string} label @param {string} path */
  const under = (label, path) => `${roots[label] ?? label}/${path}`;
  if (d.source.startsWith("package ")) return under(d.source.slice("package ".length), file);
  if (file === loaded.sourceName) return file;
  for (const p of loaded.packages) {
    const path = file.slice(p.label.length + 1);
    if (file.startsWith(`${p.label}/`) && Object.hasOwn(p.files, path)) return under(p.label, path);
  }
  const program = loaded.program;
  const own = program?.kind === "preset" ? loaded.packages.find((p) => p.name === program.package) : undefined;
  return own && Object.hasOwn(own.files, file) ? under(own.label, file) : file;
}

/**
 * A loader's diagnostic (kit/page/host's HostDiagnostic), its file named under its package's folder.
 * @param {import("../page/host/load.js").HostDiagnostic} d @param {Record<string, string>} roots  each package's folder, by name
 * @param {Parameters<typeof fileOf>[2]} loaded
 * @returns {Diagnostic}
 */
export function loadDiagnostic(d, roots, loaded) {
  const file = fileOf(d, roots, loaded);
  // the workbench check's printed form says more than a row, so it is kept, with the file it opens with renamed alike
  const composed = d.source === "composition" && file !== undefined && d.text.startsWith(`${d.file}:`);
  return diagnostic({ code: d.code, severity: d.severity, source: d.source, message: d.message, fix: d.fix, file, line: d.line }, composed ? `${file}${d.text.slice(String(d.file).length)}` : undefined);
}
