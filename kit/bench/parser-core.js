// The parser's state and helpers, shared by the parser-*.js files. A syntax
// error is recorded as a diagnostic, then the parser bails to the nearest
// recovery point (a statement or a declaration); nothing escapes `parseBench`.

import { CODES, diagnostic } from "./codes.js";

/** @import { Token, Diagnostic, Edit } from "./tree.js" */
/** @import { LineTable } from "./codes.js" */

/** Thrown after a diagnostic is recorded, to unwind to a recovery point. */
export class Bail extends Error {}

// [decide.too-big]: the tree is never more than MAX_DEPTH edges deep from the file. Parse frames
// (`nested`) count the levels they host; the links of a chain count through `link`.
const MAX_DEPTH = 150;
/** Levels that sit below the deepest parse frame without a frame of their own: a literal pattern's string and its text, a tuple pattern's bindings. */
const TAIL = 3;
/** The levels above a declaration's contents: the declaration, one edge below the file. */
const ROOT_LEVELS = 1;
const TOO_BIG_TIP = "Break this into smaller pieces with `let`.";

/** @param {Token} t */
export function describe(t) {
  if (t.kind === "eof") return "the end of the file";
  if (t.kind === "string") return "a string";
  return `\`${t.text}\``;
}

export class Parser {
  /**
   * @param {string} src
   * @param {Token[]} tokens
   * @param {LineTable} lines
   * @param {Diagnostic[]} diagnostics
   */
  constructor(src, tokens, lines, diagnostics) {
    this.src = src;
    this.tokens = tokens;
    this.lines = lines;
    this.diagnostics = diagnostics;
    this.i = 0;
    /** Whether a newline before a token ends the statement here ([settle.lex-brackets]). */
    this.sig = true;
    /** Whether a line starting `.case =>` is a new match arm here ([settle.lex-arms]). */
    this.arm = false;
    /** The edge count of the node the innermost parse frame hosts. */
    this.depth = ROOT_LEVELS;
    /** The deepest level reached since the last `measure` began. */
    this.peak = ROOT_LEVELS;
    this.lastEnd = tokens.length > 0 ? tokens[0].start : 0;
  }

  get tok() { return this.tokens[this.i]; }

  /** @param {number} [k] */
  peek(k = 0) { return this.tokens[Math.min(this.i + k, this.tokens.length - 1)]; }

  next() {
    const t = this.tokens[this.i];
    if (t.kind !== "eof") this.i++;
    this.lastEnd = t.end;
    return t;
  }

  /** @param {string} text @param {number} [k] */
  isP(text, k = 0) { const t = this.peek(k); return t.kind === "punct" && t.text === text; }

  /** @param {string} text @param {number} [k] */
  isKw(text, k = 0) { const t = this.peek(k); return t.kind === "kw" && t.text === text; }

  /** True when this token starts a new statement because of a newline before it. @param {Token} [t] */
  brk(t = this.tok) { return t.nl && this.sig; }

  /** Records an error and goes on. @param {string} code @param {string} message @param {string} tip @param {number} start @param {number} end @param {Edit[]} [edits] */
  error(code, message, tip, start, end, edits) {
    this.diagnostics.push(diagnostic(this.lines, code, message, tip, start, Math.max(start, end), edits));
  }

  /** Records an error and unwinds. @param {string} code @param {string} message @param {string} tip @param {number} start @param {number} end @param {Edit[]} [edits] @returns {never} */
  fail(code, message, tip, start, end, edits) {
    this.error(code, message, tip, start, end, edits);
    throw new Bail();
  }

  /** @param {string} expectation @param {string} [tip] @returns {never} */
  unexpected(expectation, tip) {
    const t = this.tok;
    return this.fail(CODES.UNEXPECTED, `Unexpected ${describe(t)}; expected ${expectation}.`, tip ?? `Write ${expectation} here.`, t.start, t.end);
  }

  /** @param {string} text */
  expectP(text) {
    if (this.isP(text)) return this.next();
    return this.unexpected(`\`${text}\``);
  }

  /** @param {string} text */
  expectKw(text) {
    if (this.isKw(text)) return this.next();
    return this.unexpected(`\`${text}\``);
  }

  /** An identifier (not a keyword). @param {string} what */
  expectIdent(what) {
    const t = this.tok;
    if (t.kind === "ident") return this.next();
    return this.unexpected(what);
  }

  /** A name that may be a keyword, as after a `.` or as a field ([lines.keyword-fields]). @param {string} what */
  expectName(what) {
    const t = this.tok;
    if (t.kind === "ident" || t.kind === "kw") return this.next();
    return this.unexpected(what);
  }

  /** Builds a node from `start` to the last consumed token. @param {string} type @param {number} start @param {object} [props] @returns {any} */
  mk(type, start, props) { return this.node(type, start, this.lastEnd, props); }

  /** Builds a node with an explicit end. @param {string} type @param {number} start @param {number} end @param {object} [props] @returns {any} */
  node(type, start, end, props) {
    return { type, range: [start, end], loc: { start: this.lines.at(start), end: this.lines.at(end) }, ...props };
  }

  /** Runs `fn` with a newline-significance and arm mode, restoring them after. @template T @param {boolean} sig @param {boolean} arm @param {() => T} fn @returns {T} */
  within(sig, arm, fn) {
    const s = this.sig;
    const a = this.arm;
    this.sig = sig;
    this.arm = arm;
    try { return fn(); } finally { this.sig = s; this.arm = a; }
  }

  /** Runs `fn` one nesting level deeper, refusing runaway depth. @template T @param {() => T} fn @returns {T} */
  nested(fn) {
    if (this.depth >= MAX_DEPTH - TAIL) this.fail(CODES.TOO_DEEP, "This is nested too deeply to parse.", TOO_BIG_TIP, this.tok.start, this.tok.end);
    this.depth++;
    this.peak = Math.max(this.peak, this.depth);
    try { return fn(); } finally { this.depth--; }
  }

  /** Runs `fn` and says how deep it reached, as frames and chain links count levels. @template T @param {() => T} fn @returns {{ value: T, reached: number }} */
  measure(fn) {
    const outer = this.peak;
    this.peak = this.depth;
    try {
      const value = fn();
      return { value, reached: this.peak };
    } finally {
      this.peak = Math.max(outer, this.peak);
    }
  }

  /**
   * Adds one link above a chain (`a + b + c`, `a.b.c()`) of `height` levels and returns the new
   * height; `below` is the deepest level under the new node. E021 at `start` to the cursor when the
   * chain is past the cap: the links of a chain are a loop, not nesting, so only the height tells
   * how deep the tree went.
   * @param {number} height @param {number} below @param {number} start
   */
  link(height, below, start) {
    const h = Math.max(height + 1, below);
    if (h > MAX_DEPTH) this.fail(CODES.TOO_DEEP, "This is nested too deeply to parse.", TOO_BIG_TIP, start, Math.max(this.lastEnd, start));
    this.peak = Math.max(this.peak, h);
    return h;
  }

  /** The state a recovery point restores. */
  save() { return { sig: this.sig, arm: this.arm, depth: this.depth }; }

  /** @param {{ sig: boolean, arm: boolean, depth: number }} s */
  restore(s) { this.sig = s.sig; this.arm = s.arm; this.depth = s.depth; }

  /**
   * Error recovery: skips to the next line that starts at the brace depth of the
   * construct that began at token `from`, or to a `}` that closes an enclosing one.
   * @param {number} from
   */
  skipLine(from) {
    let depth = 0;
    for (let k = from; k < this.i; k++) {
      const t = this.tokens[k];
      if (t.kind === "punct" && t.text === "{") depth++;
      else if (t.kind === "punct" && t.text === "}") depth = Math.max(0, depth - 1);
    }
    let first = true;
    while (this.tok.kind !== "eof") {
      const t = this.tok;
      if (!first && depth === 0 && (t.nl || (t.kind === "punct" && t.text === "}"))) return;
      first = false;
      if (t.kind === "punct" && t.text === "{") depth++;
      else if (t.kind === "punct" && t.text === "}") {
        if (depth === 0) return;
        depth--;
      }
      this.next();
    }
  }
}
