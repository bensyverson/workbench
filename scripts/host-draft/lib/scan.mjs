// Reading Bench text without a parser: enough for the host draft's checker, which looks for the
// draft's few new forms and leaves everything else to `wb bench check`.

/**
 * The text with every comment and every string's text blanked to spaces, newlines kept, so a
 * regular expression over it finds only code, at the same offsets as in the source. An
 * interpolation's braces and what is in them stay code ([str.interpolation]).
 * @param {string} src
 * @returns {string}
 */
export function mask(src) {
  const out = src.split('');
  /** @type {('code' | 'str')[]} */
  const modes = ['code'];
  /** brace depth inside each interpolation, innermost last */
  /** @type {number[]} */
  const depths = [];
  let i = 0;
  while (i < src.length) {
    const c = src[i];
    const mode = modes[modes.length - 1];
    if (mode === 'code') {
      if (c === '/' && src[i + 1] === '/') {
        while (i < src.length && src[i] !== '\n') { out[i] = ' '; i++; }
        continue;
      }
      if (c === "'") {
        // a Char literal: '<c>' or an escape; blank what is inside
        let j = i + 1;
        if (src[j] === '\\') j += 2; else j += 1;
        if (src[j] === "'") { for (let k = i + 1; k < j; k++) out[k] = ' '; i = j + 1; continue; }
      }
      if (c === '"') { modes.push('str'); i++; continue; }
      if (depths.length > 0) {
        if (c === '{') depths[depths.length - 1]++;
        if (c === '}') {
          if (depths[depths.length - 1] === 0) { depths.pop(); modes.pop(); i++; continue; }
          depths[depths.length - 1]--;
        }
      }
      i++;
      continue;
    }
    // in a string
    if (c === '\\') { out[i] = ' '; if (src[i + 1] !== '\n') out[i + 1] = ' '; i += 2; continue; }
    if (c === '"') { modes.pop(); i++; continue; }
    if (c === '{') { modes.push('code'); depths.push(0); i++; continue; }
    if (c === '\n') { modes.pop(); i++; continue; } // an unterminated string ends at its line
    out[i] = ' ';
    i++;
  }
  return out.join('');
}

const OPEN = '([{';
const CLOSE = ')]}';

/**
 * The offset of the bracket that closes the one at `open`, in masked text; -1 when none does.
 * @param {string} m
 * @param {number} open
 */
export function closing(m, open) {
  let depth = 0;
  for (let i = open; i < m.length; i++) {
    if (OPEN.includes(m[i])) depth++;
    else if (CLOSE.includes(m[i])) {
      depth--;
      if (depth === 0) return i;
    }
  }
  return -1;
}

/**
 * Splits masked text at its top-level commas: each piece with its offset in `m`, trimmed.
 * @param {string} m
 * @param {number} from
 * @param {number} to
 * @returns {{ text: string, at: number }[]}
 */
export function splitTop(m, from, to) {
  /** @type {{ text: string, at: number }[]} */
  const parts = [];
  let depth = 0;
  let start = from;
  for (let i = from; i <= to; i++) {
    const c = i === to ? ',' : m[i];
    if (OPEN.includes(c)) depth++;
    else if (CLOSE.includes(c)) depth--;
    else if (c === ',' && depth === 0) {
      const raw = m.slice(start, i);
      const lead = raw.length - raw.trimStart().length;
      if (raw.trim() !== '') parts.push({ text: raw.trim(), at: start + lead });
      start = i + 1;
    }
  }
  return parts;
}

/**
 * The 1-based line and column of an offset.
 * @param {string} src
 * @param {number} at
 */
export function place(src, at) {
  const before = src.slice(0, at);
  const line = before.split('\n').length;
  const col = at - before.lastIndexOf('\n');
  return { line, col };
}

/**
 * A declaration with a braced body: `record <Name> { … }`, `union <Name> { … }`,
 * `fn <name>(…)`: where it is and where its body opens and closes.
 * @typedef {{ kind: string, name: string, at: number, open: number, close: number }} Decl
 */

/**
 * Every `record` and `union` declaration of the masked text, with its body's brackets.
 * @param {string} m
 * @returns {Decl[]}
 */
export function typeDecls(m) {
  /** @type {Decl[]} */
  const found = [];
  for (const hit of m.matchAll(/\b(record|union|enum)\s+([A-Za-z_]\w*)\s*(?:<[^>{]*>)?\s*\{/g)) {
    const open = (hit.index ?? 0) + hit[0].length - 1;
    found.push({ kind: hit[1], name: hit[2], at: hit.index ?? 0, open, close: closing(m, open) });
  }
  return found;
}

/**
 * Every `fn <name>(` of the masked text, with its parameter list's brackets.
 * @param {string} m
 * @param {string} [name] only this name
 * @returns {Decl[]}
 */
export function fnDecls(m, name) {
  /** @type {Decl[]} */
  const found = [];
  for (const hit of m.matchAll(/\bfn\s+([A-Za-z_]\w*)\s*(?:<[^>(]*>)?\s*\(/g)) {
    if (name !== undefined && hit[1] !== name) continue;
    const open = (hit.index ?? 0) + hit[0].length - 1;
    found.push({ kind: 'fn', name: hit[1], at: hit.index ?? 0, open, close: closing(m, open) });
  }
  return found;
}

/**
 * A parameter or field written `[<words>] <name>: <type> [= <default>]`, split.
 * @param {string} text
 * @returns {{ words: string[], name: string, type: string } | null}
 */
export function binding(text) {
  const hit = /^((?:[A-Za-z_]\w*\s+)*)([A-Za-z_]\w*)\s*:\s*([\s\S]*?)\s*(?:=(?!>)[\s\S]*)?$/.exec(text);
  if (hit === null) return null;
  const words = hit[1].trim() === '' ? [] : hit[1].trim().split(/\s+/);
  return { words, name: hit[2], type: hit[3].trim() };
}
