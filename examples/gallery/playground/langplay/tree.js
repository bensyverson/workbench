// Turns the parse tree into what the views draw: a flat preorder list, tree rows, the colored source
// and the span a selected node covers. Everything is iterative, so a deep tree cannot overflow the stack.
import { lineCol, escapeShow } from "./peg-run.js";

export const MAX_ROWS = 1500;
export const PALETTE = 12;

export const quote = (s, max) => `"${escapeShow(s.length > max ? s.slice(0, max - 1) + "…" : s)}"`;

// Preorder: a node's id is its place in the list, so ids are stable while only the view settings change.
export function flatten(root) {
  const flat = [];
  const stack = [[root, -1, 0]];
  while (stack.length) {
    const [node, parent, depth] = stack.pop();
    const id = flat.length;
    flat.push({ id, r: node.r, s: node.s, e: node.e, parent, depth, kids: [] });
    if (parent >= 0) flat[parent].kids.push(id);
    for (let i = node.k.length - 1; i >= 0; i--) stack.push([node.k[i], id, depth + 1]);
  }
  return flat;
}

// Which node owns each character: the innermost one covering it. The root owns what no other node does.
export function ownersOf(flat, n) {
  const own = new Array(n).fill(-1);
  for (const f of flat) if (f.id > 0) for (let i = f.s; i < f.e; i++) own[i] = f.id;
  return own;
}

// A rule gets a color only if it owns some character that is not a blank, so the colors tell apart what
// can be seen. They are given in order of first appearance, so the same grammar colors the same way.
export function legendOf(flat, own, text) {
  const visible = new Set();
  own.forEach((id, i) => { if (id >= 0 && text[i].trim() !== "") visible.add(flat[id].r); });
  const ci = new Map();
  for (const f of flat) if (visible.has(f.r) && !ci.has(f.r) && ci.size < PALETTE) ci.set(f.r, ci.size);
  return { ci, legend: [...ci].map(([rule, c]) => ({ rule, ci: c })) };
}

const colorOf = (ci, rule) => ci.get(rule) ?? -1;

// One row per node, or per chain of single-child nodes over one span when `simplify` is on.
export function rowsOf(flat, text, maxDepth, simplify, selected, ci) {
  const rows = [];
  const rowOf = new Array(flat.length).fill(-1);
  const rdepth = new Array(flat.length).fill(0);
  let truncated = false;
  for (const f of flat) {
    const parent = f.parent >= 0 ? flat[f.parent] : null;
    const merge = simplify && parent !== null && parent.kids.length === 1 && parent.s === f.s && parent.e === f.e && rowOf[parent.id] >= 0;
    if (merge) {
      const row = rows[rowOf[parent.id]];
      row.label += ` > ${f.r}`;
      row.kids = f.kids.length;
      row.ci = colorOf(ci, f.r);
      row.sel = row.sel || f.id === selected;
      rowOf[f.id] = rowOf[parent.id];
      rdepth[f.id] = rdepth[parent.id];
      continue;
    }
    const depth = parent ? rdepth[parent.id] + 1 : 1;
    rdepth[f.id] = depth;
    if (depth > maxDepth) continue;
    if (rows.length >= MAX_ROWS) { truncated = true; break; }
    rowOf[f.id] = rows.length;
    rows.push({ id: f.id, depth, label: f.r, text: "", s: f.s, e: f.e, ci: colorOf(ci, f.r), kids: f.kids.length, cut: false, sel: f.id === selected });
  }
  for (const row of rows) {
    row.cut = row.kids > 0 && row.depth >= maxDepth;
    if (row.kids === 0) row.text = quote(text.slice(row.s, row.e), 40);
  }
  if (truncated) rows.push({ id: -1, depth: 1, label: `the list is cut at ${MAX_ROWS} rows`, text: "", s: 0, e: 0, ci: -1, kids: 0, cut: false, sel: false });
  return rows;
}

// The source as runs, each with the color of the innermost node over it, the selected span flagged
// and the error place flagged; `node` is the id of the node it belongs to, -1 for none (a click on it selects that node). A run of zero length at the end marks an error at the end of the input.
export function segmentsOf(text, flat, own, ci, selected, errorIndex) {
  const n = text.length;
  const sel = selected >= 0 && selected < flat.length ? flat[selected] : null;
  const out = [];
  let from = 0, key = null;
  const flush = (to) => {
    if (to <= from) return;
    const o = (key >> 2) - 1;
    out.push({ text: text.slice(from, to), ci: o < 0 ? -1 : colorOf(ci, flat[o].r), rule: o < 0 ? "" : flat[o].r, node: o, sel: (key & 1) === 1, err: (key & 2) === 2 });
  };
  const errEnd = errorIndex >= 0 && errorIndex < n && text.codePointAt(errorIndex) > 0xffff ? errorIndex + 2 : errorIndex + 1;
  for (let i = 0; i < n; i++) {
    // key: (owner id + 1) * 4, plus 1 inside the selected span, plus 2 at the error place
    const now = (own[i] + 1) * 4 + (sel !== null && i >= sel.s && i < sel.e ? 1 : 0) + (i >= errorIndex && i < errEnd && errorIndex >= 0 ? 2 : 0);
    if (key === null) key = now;
    else if (now !== key) { flush(i); from = i; key = now; }
  }
  flush(n);
  if (errorIndex >= n) out.push({ text: "", ci: -1, rule: "", node: -1, sel: false, err: true });
  return out;
}

export function selectionInfo(flat, text, selected) {
  if (selected < 0 || selected >= flat.length) return { info: "", text: "" };
  const f = flat[selected];
  const a = lineCol(text, f.s), b = lineCol(text, f.e);
  const place = a.line === b.line ? `line ${a.line}, columns ${a.column} to ${b.column}` : `line ${a.line} column ${a.column} to line ${b.line} column ${b.column}`;
  const kids = f.kids.length === 0 ? "no children" : `${f.kids.length} child${f.kids.length === 1 ? "" : "ren"}`;
  return { info: `${f.r}: characters ${f.s} to ${f.e} (${f.e - f.s} long), ${place}, ${kids}`, text: quote(text.slice(f.s, f.e), 200) };
}
