// One diagnostic as a report holds it, whichever module of the kit said it, with the row it prints as.

/**
 * @typedef {object} Diagnostic
 * @property {string} code
 * @property {"error" | "warning"} severity
 * @property {string} source  who said it: "package <name>", "glue", "composition", "run" or "page"
 * @property {string} message
 * @property {string} [fix]
 * @property {string} [file]
 * @property {number} [line]
 * @property {string} [part]
 * @property {string} [view]  `<part>.view.<view>`
 * @property {string | null} [T]  the instant, as rational text; null is before the first
 * @property {string} text  the row, or rows, `format` prints for it
 */

/** A module the loader made is not a file anyone can open, and its URL holds the whole module. @param {string} s */
const noModuleURLs = (s) => s.replace(/\b(?:data:text\/javascript|blob:)[^\s'")]*/g, "<module>");

/** Where a diagnostic is, as the head of its row. @param {Omit<Diagnostic, "text">} d */
const place = (d) => (d.file ? `${d.file}${d.line ? `:${d.line}` : ""}: ` : "");

/** The row: place, code, part and instant for what a run or a page said, message, and the remedy under it. @param {Omit<Diagnostic, "text">} d */
function row(d) {
  const ran = d.source === "run" || d.source === "page";
  const part = ran && d.part ? ` ${d.part}` : "";
  const at = !ran || d.T === undefined ? "" : d.T === null ? (d.part ? " at init" : "") : ` at T=${d.T}`;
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
 * A loader's diagnostic (kit/page/host's HostDiagnostic), its file named under the package's folder.
 * @param {import("../page/host/load.js").HostDiagnostic} d @param {Record<string, string>} roots  each package's folder, by name
 * @returns {Diagnostic}
 */
export function loadDiagnostic(d, roots) {
  const label = d.source.startsWith("package ") ? d.source.slice("package ".length) : null;
  const file = d.file && !d.file.startsWith("data:") ? (label === null ? d.file : `${roots[label] ?? label}/${d.file}`) : undefined;
  const composed = d.source === "composition" && file !== undefined && d.text.startsWith(`${d.file}:`);
  return diagnostic({ code: d.code, severity: d.severity, source: d.source, message: d.message, fix: d.fix, file, line: d.line }, composed ? d.text : undefined);
}
