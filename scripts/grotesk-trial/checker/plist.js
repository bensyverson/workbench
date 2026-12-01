// A minimal OpenStep plist reader, enough for a .glyphs file: dictionaries `{ key = value; }`, arrays `( a, b )`,
// quoted strings with backslash escapes, bare strings, and `//` and `/* */` comments. Every scalar is a string (the
// format has no numbers or booleans of its own); data `<...>` and dates are not read. Written for the checker, so that
// the export is judged by a reader that does not share the leg's writer.

export class PlistError extends Error {
  /** @param {string} message @param {number} line @param {number} column */
  constructor(message, line, column) {
    super(`${message} (line ${line}, column ${column})`);
    this.name = "PlistError";
    this.line = line;
    this.column = column;
  }
}

const BARE = /[A-Za-z0-9_.$/:+\-@]/;
const ESCAPES = /** @type {Record<string, string>} */ ({ n: "\n", t: "\t", r: "\r", '"': '"', "\\": "\\" });

/**
 * @param {string} text
 * @returns {string | unknown[] | Record<string, unknown>}
 */
export function parsePlist(text) {
  let i = 0;
  /** @param {string} message @returns {never} */
  const fail = (message) => {
    const before = text.slice(0, i).split("\n");
    throw new PlistError(message, before.length, before[before.length - 1].length + 1);
  };
  const space = () => {
    for (;;) {
      while (i < text.length && /\s/.test(text[i])) i++;
      if (text.startsWith("//", i)) { while (i < text.length && text[i] !== "\n") i++; continue; }
      if (text.startsWith("/*", i)) {
        const end = text.indexOf("*/", i + 2);
        if (end < 0) fail("an unterminated comment");
        i = end + 2;
        continue;
      }
      return;
    }
  };
  const string = () => {
    if (text[i] === '"') {
      i++;
      let s = "";
      while (i < text.length && text[i] !== '"') {
        if (text[i] === "\\") { i++; s += ESCAPES[text[i]] ?? text[i]; } else s += text[i];
        i++;
      }
      if (i >= text.length) fail("an unterminated string");
      i++;
      return s;
    }
    const start = i;
    while (i < text.length && BARE.test(text[i])) i++;
    if (i === start) fail(`expected a value, found ${i < text.length ? JSON.stringify(text[i]) : "the end"}`);
    return text.slice(start, i);
  };
  /** @returns {any} */
  const value = () => {
    space();
    if (text[i] === "{") {
      i++;
      /** @type {Record<string, unknown>} */
      const d = {};
      for (;;) {
        space();
        if (i >= text.length) fail("an unclosed dictionary");
        if (text[i] === "}") { i++; return d; }
        const key = string();
        space();
        if (text[i] !== "=") fail(`expected = after the key ${JSON.stringify(key)}`);
        i++;
        d[key] = value();
        space();
        if (text[i] === ";") i++;
        else if (text[i] !== "}") fail("expected ; or }");
      }
    }
    if (text[i] === "(") {
      i++;
      /** @type {unknown[]} */
      const a = [];
      for (;;) {
        space();
        if (i >= text.length) fail("an unclosed array");
        if (text[i] === ")") { i++; return a; }
        a.push(value());
        space();
        if (text[i] === ",") i++;
        else if (text[i] !== ")") fail("expected , or )");
      }
    }
    return string();
  };
  const root = value();
  space();
  if (i < text.length) fail("text after the end of the document");
  return root;
}
