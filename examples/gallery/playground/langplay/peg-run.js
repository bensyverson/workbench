// Runs rules from peg-grammar.js over a text: packrat memo, a step budget, the farthest-failure rule
// for error places, and per-rule counters.

export const STEP_BUDGET = 3000000;

class Budget extends Error {}

export const escapeShow = (s) => s.replace(/\\/g, "\\\\").replace(/\n/g, "\\n").replace(/\t/g, "\\t").replace(/\r/g, "\\r").replace(/"/g, '\\"');

const clsMatch = (e, c) => {
  let inside = false;
  for (const [a, b] of e.r) if (c >= a && c <= b) { inside = true; break; }
  return inside !== e.neg;
};

const isSilent = (name) => name.startsWith("_");

export function runParse(g, text, budget = STEP_BUDGET) {
  const n = text.length;
  let far = -1, expected = new Set(), quiet = 0, steps = 0;
  const memo = new Map();
  const stats = new Map();
  for (const k of g.rules.keys()) { memo.set(k, new Map()); stats.set(k, { rule: k, line: g.rules.get(k).line, calls: 0, hits: 0, matches: 0 }); }
  const fail = (i, d) => {
    if (quiet) return;
    if (i > far) { far = i; expected = new Set(); }
    if (i === far) expected.add(d);
  };
  function ev(e, i, kids) {
    if (++steps > budget) throw new Budget();
    switch (e.k) {
      case "lit":
        if (text.startsWith(e.s, i)) return i + e.s.length;
        fail(i, `"${escapeShow(e.s)}"`); return -1;
      case "cls": {
        if (i < n) {
          const ch = String.fromCodePoint(text.codePointAt(i));
          if (clsMatch(e, ch)) return i + ch.length;
        }
        fail(i, e.src); return -1;
      }
      case "any":
        if (i < n) return i + (text.codePointAt(i) > 0xffff ? 2 : 1);
        fail(i, "any character"); return -1;
      case "ref": {
        const st = stats.get(e.n);
        st.calls++;
        const m = memo.get(e.n);
        const silent = isSilent(e.n);
        const key = i * 2 + (quiet ? 1 : 0);
        let hit = m.get(key);
        if (hit === undefined) {
          const k = [];
          // What a silent rule could not match is told as the rule's own name, not as its pieces
          // ("expected Hex", not a character class), and a blank it merely could have taken is not told at all.
          if (silent) quiet++;
          const end = ev(g.rules.get(e.n).body, i, k);
          if (silent) quiet--;
          if (end >= 0) st.matches++;
          hit = { end, node: end >= 0 ? { r: e.n, s: i, e: end, k } : null };
          m.set(key, hit);
        } else st.hits++;
        if (hit.end < 0 && silent) fail(i, e.n.replace(/^_+/, "") || "blank");
        if (hit.end >= 0 && !silent) kids.push(hit.node);
        return hit.end;
      }
      case "seq": {
        const kl = kids.length;
        let j = i;
        for (const x of e.a) { j = ev(x, j, kids); if (j < 0) { kids.length = kl; return -1; } }
        return j;
      }
      case "alt":
        for (const x of e.a) {
          const kl = kids.length;
          const r = ev(x, i, kids);
          if (r >= 0) return r;
          kids.length = kl;
        }
        return -1;
      case "rep": {
        const kl0 = kids.length;
        let j = i, count = 0;
        while (count < e.max) {
          const kl = kids.length;
          const r = ev(e.e, j, kids);
          if (r < 0) { kids.length = kl; break; }
          count++;
          if (r === j) break;
          j = r;
        }
        if (count < e.min) { kids.length = kl0; return -1; }
        return j;
      }
      case "and": case "not": {
        quiet++;
        const r = ev(e.e, i, []);
        quiet--;
        const ok = (r >= 0) === (e.k === "and");
        // `!.` is the idiom for "the end of the input"; when it fails, the end is what was expected here.
        if (!ok && e.k === "not" && e.e.k === "any") fail(i, "end of input");
        return ok ? i : -1;
      }
      default: return -1;
    }
  }
  const done = (extra) => ({ steps: Math.min(steps, budget), memoHits: [...stats.values()].reduce((a, s) => a + s.hits, 0), stats: [...stats.values()], ...extra });
  const top = [];
  let end;
  try {
    // the start rule is called as a ref so it is counted; a silent start rule has no tree, so wrap it
    end = ev({ k: "ref", n: g.start }, 0, top);
  } catch (err) {
    if (err instanceof Budget) return done({ gaveUp: `gave up after ${budget.toLocaleString("en-US")} steps: a grammar or a source that backtracks without end` });
    if (err instanceof RangeError) return done({ gaveUp: "the source is nested too deeply for this parser" });
    throw err;
  }
  if (end === n) {
    if (top.length === 0) top.push({ r: g.start, s: 0, e: n, k: [] });
    return done({ parsed: true, tree: top[0] });
  }
  let idx = Math.max(far, end);
  const exp = idx === far ? new Set(expected) : new Set();
  if (end >= 0 && end === idx) exp.add("end of input");
  if (idx < 0) idx = 0;
  const list = [...exp].sort();
  const found = idx < n ? `'${escapeShow(String.fromCodePoint(text.codePointAt(idx)))}'` : "the end of the input";
  const shown = list.slice(0, 8).join(", ") + (list.length > 8 ? ", …" : "");
  const message = list.length ? `expected ${shown}; found ${found}` : `unexpected ${found}`;
  return done({ parsed: false, index: idx, message, expected: list, found });
}

// Line and column (both from 1) of a UTF-16 offset. Only \n ends a line (a CRLF text keeps its \r at
// each line's end); the column counts characters, so a character beyond U+FFFF is one column, not two.
export function lineCol(text, idx) {
  let line = 1, last = -1;
  for (let k = 0; k < idx && k < text.length; k++) if (text.charCodeAt(k) === 10) { line++; last = k; }
  let column = 1;
  for (let k = last + 1; k < idx && k < text.length; k++) {
    const c = text.charCodeAt(k);
    if (c >= 0xd800 && c <= 0xdbff) k++;
    column++;
  }
  return { line, column };
}
