// What a tool may be handed and may do: closed, typed sets, with the shape of each. kit/define checks a declaration's
// names against them, kit/view a panel's previews and sends, and kit/core what a tool asks for, so the three agree.
// A fact's value is plain data; the `diagnostics` one is kit/core's ListedDiagnostic, as its list holds them. No
// imports, so a Core and a check can read it with nothing else.

/** @param {unknown} v @returns {v is Record<string, unknown>} */
const isRecord = (v) => v !== null && typeof v === "object" && !Array.isArray(v);
/** @param {unknown} v */
const isLine = (v) => Number.isInteger(v) && /** @type {number} */ (v) >= 1;
/** @param {Record<string, unknown>} v @param {readonly string[]} keys */
const unknownKey = (v, keys) => Object.keys(v).find((k) => !keys.includes(k));

const TEXTS = ["source", "code", "message", "text"];
const OPTIONAL_TEXTS = ["fix", "file"];
const DIAGNOSTIC_KEYS = [...TEXTS, "severity", ...OPTIONAL_TEXTS, "line"];

/** @param {unknown} d @returns {string | null} */
function diagnosticProblem(d) {
  if (!isRecord(d)) return "is not an object";
  const extra = unknownKey(d, DIAGNOSTIC_KEYS);
  if (extra !== undefined) return `has the key '${extra}', and a diagnostic has ${DIAGNOSTIC_KEYS.join(", ")}`;
  const text = TEXTS.find((k) => typeof d[k] !== "string");
  if (text !== undefined) return `has no string '${text}'`;
  if (d.severity !== "error" && d.severity !== "warning") return 'has a severity that is not "error" or "warning"';
  const other = OPTIONAL_TEXTS.find((k) => d[k] !== undefined && typeof d[k] !== "string");
  if (other !== undefined) return `has a '${other}' that is not a string`;
  return d.line === undefined || isLine(d.line) ? null : "has a line that is not a whole number, 1 or more";
}

/**
 * Each fact: why a value is not one, or null.
 * @type {Readonly<Record<string, (value: unknown) => string | null>>}
 */
export const TOOL_FACTS = Object.freeze({
  diagnostics: (value) => {
    if (!Array.isArray(value)) return "is a list of diagnostics, [] when there are none";
    for (const [i, d] of value.entries()) {
      const problem = diagnosticProblem(d);
      if (problem) return `[${i}] ${problem}`;
    }
    return null;
  },
});

/**
 * Each action: why a `with` is not what it takes, or null; and how to write it.
 * @type {Readonly<Record<string, { problem: (value: unknown) => string | null, fix: string }>>}
 */
export const TOOL_ACTIONS = Object.freeze({
  reveal: {
    problem: (value) => {
      if (!isRecord(value)) return "takes { file, line }";
      const extra = unknownKey(value, ["file", "line"]);
      if (extra !== undefined) return `has the key '${extra}', and reveal takes file and line`;
      if (typeof value.file !== "string" || !value.file) return "needs file, a file's name";
      return isLine(value.line) ? null : "needs line, a whole number counted from 1";
    },
    fix: 'send: { act: "reveal", with: { file: <diagnostic>.file, line: <diagnostic>.line } }, on a diagnostic that has both',
  },
});

/** @param {string} name  one of TOOL_FACTS' @param {unknown} value */
export const factProblem = (name, value) => TOOL_FACTS[name](value);
/** @param {string} name  one of TOOL_ACTIONS' @param {unknown} value */
export const actionProblem = (name, value) => TOOL_ACTIONS[name].problem(value);
