// Writes a Program in the host draft as today's Bench, so `wb bench check` can check the rest of
// it: the draft's new forms become stand-ins (stub/plus.bench, the draft's host.bench) and its
// new words become spaces. Every line stays where it was, but one: a `use` of the stand-ins is
// added as line 2, and host-check.mjs moves the checker's line numbers back by one.
import { closing, mask } from './scan.mjs';

const WIDTHS = ['u16', 'i16', 'u32', 'i32', 'i64', 'u64', 'f32', 'f64'];
const ENDS = ['le', 'be'];
/** The draft's `Bytes` readers, `<b>.<name>(<at>)` ([host.bytes]). */
export const GETTERS = WIDTHS.flatMap((w) => ENDS.map((e) => `${w}${e}`));
/** The draft's `Bytes` writers, `<b>.<name>(<at>, <v>)` on a `var`, and `fill`, `setBytes`. */
export const SETTERS = [...WIDTHS.flatMap((w) => ENDS.map((e) => `set${w[0].toUpperCase()}${w.slice(1)}${e}`)), 'fill', 'setBytes'];
/** The names of the `view` package the draft adds. */
const VIEW_ADDED = ['image', 'pick', 'drop'];

/** @typedef {{ from: number, to: number, text: string }} Edit */

/** @param {string} s keeps the newlines of `s`, blanks the rest */
const blank = (s) => s.replace(/[^\n]/g, ' ');

/**
 * Today's Bench for one file of the draft.
 * @param {string} src
 * @param {{ host: string, plus: string }} stubs the `use` paths of the draft's host.bench and of stub/plus.bench
 * @returns {{ text: string }}
 */
export function desugar(src, stubs) {
  const m = mask(src);
  /** @type {Edit[]} */
  const edits = [];
  /** @param {number} from @param {number} to @param {string} text */
  const edit = (from, to, text) => edits.push({ from, to, text });
  /** @type {Set<string>} */
  const plus = new Set();

  // `use host` is the draft's host.bench
  for (const hit of m.matchAll(/\buse\s+(host)\b/g)) {
    const at = (hit.index ?? 0) + hit[0].length - 4;
    edit(at, at + 4, `"${stubs.host}"`);
  }
  // the names the draft adds to `view` come from the stand-ins
  for (const hit of m.matchAll(/\buse\s+view\s*\{/g)) {
    const open = (hit.index ?? 0) + hit[0].length - 1;
    const close = closing(m, open);
    const inner = m.slice(open + 1, close);
    const names = inner.split(',').map((s) => s.trim()).filter((s) => s !== '');
    const kept = names.filter((n) => !VIEW_ADDED.includes(n.split(/\s+/)[0]));
    if (kept.length === names.length) continue;
    if (names.some((n) => n.split(/\s+/)[0] === 'image')) plus.add('image');
    const lines = inner.split('\n').length - 1;
    edit(open + 1, close, ` ${kept.join(', ')} ${'\n'.repeat(lines)}`);
  }
  // `i64` and `u64` are not in today's Bench: `f64` keeps them apart from `int`, `u32` keeps bit operators
  for (const hit of m.matchAll(/\b([iu])64\b/g)) {
    const at = hit.index ?? 0;
    edit(at, at + 3, hit[1] === 'i' ? 'f64' : 'u32');
  }
  // `persist` is a word on a state field
  for (const hit of m.matchAll(/\bpersist\b(?=\s+[A-Za-z_])/g)) {
    const at = hit.index ?? 0;
    edit(at, at + 7, '       ');
  }
  // a `.file` Control plays its Event input as a `.record` Control would
  for (const hit of m.matchAll(/(\bcontrol\s+[A-Za-z_]\w*\s*=\s*)\.file\b(\s*\()?/g)) {
    const at = (hit.index ?? 0) + hit[1].length;
    edit(at, at + 5, '.record');
    if (hit[2] !== undefined) {
      const open = (hit.index ?? 0) + hit[0].length - 1;
      const close = closing(m, open);
      edit(open, close + 1, blank(src.slice(open, close + 1)));
    }
  }
  // `on: pick(<input>)` and `drop: drop(<input>)` go, with a comma beside them
  for (const hit of m.matchAll(/\b(?:on|drop)\s*:\s*(?:pick|drop)\s*\(/g)) {
    const at = hit.index ?? 0;
    const close = closing(m, at + hit[0].length - 1);
    let from = at;
    let to = close + 1;
    let r = to;
    while (r < m.length && /\s/.test(m[r])) r++;
    if (m[r] === ',') to = r + 1;
    else {
      let l = from - 1;
      while (l >= 0 && /\s/.test(m[l])) l--;
      if (m[l] === ',') from = l;
    }
    edit(from, to, blank(src.slice(from, to)));
  }
  // `Bytes(count: <n>)`
  for (const hit of m.matchAll(/\bBytes\s*\(\s*count\s*:/g)) {
    const at = hit.index ?? 0;
    edit(at, at + hit[0].length, 'bytesCount(');
    plus.add('bytesCount');
  }
  // `<place>.set<Width><end>(<at>, <v>)` changes its place, as `push` does: a stand-in takes it `inout`
  for (const hit of m.matchAll(new RegExp(`\\.(${SETTERS.join('|')})\\s*\\(`, 'g'))) {
    const dot = hit.index ?? 0;
    let start = dot;
    while (start > 0) {
      const c = m[start - 1];
      if (/[\w.]/.test(c)) start--;
      else if (c === ']') {
        let depth = 0;
        let j = start - 1;
        for (; j >= 0; j--) { if (m[j] === ']') depth++; else if (m[j] === '[') { depth--; if (depth === 0) break; } }
        start = j;
      } else break;
    }
    if (start === dot) continue;
    edit(start, dot + hit[0].length, `${hit[1]}(&${src.slice(start, dot)}, `);
    plus.add(hit[1]);
  }
  for (const hit of m.matchAll(new RegExp(`\\b(${GETTERS.join('|')})\\s*\\(`, 'g'))) plus.add(hit[1]);
  if (/(?<![\w.])image\s*\(/.test(m)) plus.add('image');
  // `file <c>: Bytes = "<path>"` is an empty `Bytes` here; rules.mjs checks the file is there
  for (const hit of m.matchAll(/\bfile(\s+[A-Za-z_]\w*\s*:\s*(?:host\.)?Bytes\s*=\s*)"/g)) {
    const at = hit.index ?? 0;
    const end = src.indexOf('"', at + hit[0].length);
    edit(at, end + 1, `let${hit[1]}bytesCount(0)`);
    plus.add('bytesCount');
  }

  // a file's own function of a stand-in's name is its own
  for (const hit of m.matchAll(/\bfn\s+([A-Za-z_]\w*)/g)) plus.delete(hit[1]);
  let text = apply(src, edits);
  const first = text.indexOf('\n');
  const added = plus.size === 0 ? '' : `use "${stubs.plus}" { ${[...plus].sort().join(', ')} }`;
  text = first < 0 ? `${text}\n${added}` : `${text.slice(0, first)}\n${added}${text.slice(first)}`;
  return { text };
}

/**
 * Applies edits, the last first; an edit inside one already applied is dropped.
 * @param {string} src
 * @param {Edit[]} edits
 */
function apply(src, edits) {
  let out = src;
  let floor = Infinity;
  for (const e of [...edits].sort((a, b) => b.from - a.from)) {
    if (e.to > floor) continue;
    out = out.slice(0, e.from) + e.text + out.slice(e.to);
    floor = e.from;
  }
  return out;
}
