// Diagnostic codes for Bench's syntax phase (letter E). Each code is documented
// in README.md; the tests assert them by value.

export const CODES = {
  UNEXPECTED: "E001",
  UNTERMINATED: "E002",
  BAD_CHAR: "E003",
  BAD_NUMBER: "E004",
  EDITION: "E005",
  STAGE2: "E006",
  REFUSED_WORD: "E007",
  LEADING_OPERATOR: "E008",
  NON_ASSOCIATIVE: "E009",
  COALESCE_ARITHMETIC: "E010",
  NEGATED_POWER: "E011",
  BAD_FORMAT: "E012",
  SEMICOLON: "E013",
  BARE_RANGE: "E014",
  BAD_PATTERN: "E015",
  USE_FIRST: "E016",
  BLOCK_COMMENT: "E017",
  ELSE_NEWLINE: "E018",
  RANGE_OUTSIDE_FOR: "E019",
  TOP_LEVEL_VAR: "E020",
  TOO_DEEP: "E021",
};

/**
 * Offset-to-position lookups for one source text.
 */
export class LineTable {
  /** @param {string} src */
  constructor(src) {
    /** @type {number[]} */
    this.starts = [0];
    for (let i = 0; i < src.length; i++) if (src.charCodeAt(i) === 10) this.starts.push(i + 1);
  }

  /**
   * @param {number} offset
   * @returns {{ line: number, column: number }} line from 1, column from 0
   */
  at(offset) {
    let lo = 0;
    let hi = this.starts.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (this.starts[mid] <= offset) lo = mid; else hi = mid - 1;
    }
    return { line: lo + 1, column: offset - this.starts[lo] };
  }
}

/**
 * Builds a diagnostic in kit/parse's shape.
 * @param {LineTable} lines
 * @param {string} code
 * @param {string} message
 * @param {string} tip
 * @param {number} start
 * @param {number} end
 * @param {import("./tree.js").Edit[]} [edits]
 * @returns {import("./tree.js").Diagnostic}
 */
export function diagnostic(lines, code, message, tip, start, end, edits) {
  /** @type {import("./tree.js").Diagnostic} */
  const d = {
    code, severity: "error", message, tip,
    loc: { start: lines.at(start), end: lines.at(end) },
    range: [start, end],
  };
  if (edits) d.edits = edits;
  return d;
}
