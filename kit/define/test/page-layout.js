// The Page Layout workbench, as far as the CPU tier's stage 1 needs it: a Dialect declared in the test (never DMG's or
// fields' vocabulary, per the AGENTS.md ruling "Serve more than the founding examples") whose `breaks` slot runs in
// the CPU tier and whose `measure` slot stays Bench. Its Library is Knuth–Plass's line breaker from the CPU tier draft
// (project/2026-11-27-cpu-tier-draft.md, "Knuth–Plass line breaking"), and `probe` is the same code as plain
// JavaScript, the oracle the lowered breaker is held to. A fixture, not a test file: it declares no tests.
import { defineDialect, defineGrammar, name, lambda, exact, list, struct, enumOf } from "../index.js";

export const ITEM = struct({ kind: enumOf(["box", "glue", "penalty"]), width: "f64", stretch: "f64", shrink: "f64", penalty: "f64" });

/** The breaker's sources, as the draft writes them. */
export const KP = {
  INF: { const: "10000" },
  at: { fn: "(xs, i) => xs[i] ?? 0" },
  isBreak: { fn: `(items, b) => {
  const it = items[b];
  if (it == null) return false;
  if (it.kind === "penalty") return it.penalty < INF;
  const before = items[b - 1];
  return it.kind === "glue" && before != null && before.kind === "box";
}` },
  demerits: { fn: `(r, pen) => {
  const d = (1 + 100 * Math.abs(r) ** 3) ** 2;
  if (pen >= 0) return d + pen ** 2;
  if (pen > -INF) return d - pen ** 2;
  return d;
}` },
  breakLines: { fn: `(items, width, tolerance) => {
  const sw = [];
  const sy = [];
  const sz = [];
  let w = 0;
  let y = 0;
  let z = 0;
  for (let i = 0; i < items.length; i++) {
    sw.push(w);
    sy.push(y);
    sz.push(z);
    const it = items[i];
    if (it.kind !== "penalty") w += it.width;
    if (it.kind === "glue") {
      y += it.stretch;
      z += it.shrink;
    }
  }
  sw.push(w);
  sy.push(y);
  sz.push(z);

  const nodes = [{ pos: 0, demerits: 0, prev: -1 }];
  let active = [0];
  for (let b = 0; b < items.length; b++) {
    if (!isBreak(items, b)) continue;
    const it = items[b];
    const pen = it.kind === "penalty" ? it.penalty : 0;
    const tail = it.kind === "penalty" ? it.width : 0;
    const keep = [];
    let best = -1;
    let bestD = 0;
    for (const k of active) {
      const n = nodes[k];
      if (n == null) continue;
      const room = width - (at(sw, b) - at(sw, n.pos) + tail);
      const give = room >= 0 ? at(sy, b) - at(sy, n.pos) : at(sz, b) - at(sz, n.pos);
      const r = give > 0 ? room / give : room === 0 ? 0 : room > 0 ? INF : -INF;
      if (r < -1) continue;
      if (pen > -INF) keep.push(k);
      if (r <= tolerance) {
        const d = n.demerits + demerits(r, pen);
        if (best === -1 || d < bestD) {
          best = k;
          bestD = d;
        }
      }
    }
    if (best !== -1) {
      keep.push(nodes.length);
      nodes.push({ pos: b + 1, demerits: bestD, prev: best });
    }
    active = keep;
    if (active.length === 0) return [];
  }

  let last = -1;
  let lastD = 0;
  for (let k = 0; k < nodes.length; k++) {
    const n = nodes[k];
    if (n.pos === items.length && (last === -1 || n.demerits < lastD)) {
      last = k;
      lastD = n.demerits;
    }
  }
  const out = [];
  let k = last;
  while (k > 0) {
    const n = nodes[k];
    if (n == null) break;
    out.push(n.pos - 1);
    k = n.prev;
  }
  for (let i = 0; i < Math.floor(out.length / 2); i++) {
    const j = out.length - 1 - i;
    const t = at(out, i);
    out[i] = at(out, j);
    out[j] = t;
  }
  return out;
}` },
};

/**
 * The Page Layout Dialect, with `extra` Library entries and slot conventions merged in.
 * @param {{ library?: Record<string, any>, slots?: Record<string, any>, targets?: Record<string, any>, spaces?: Record<string, any> }} [extra]
 */
export function pageLayout(extra = {}) {
  return defineDialect({
    name: "pageLayout", numberType: "f64", text: () => "",
    spaces: { page: { pure: true }, ...(extra.spaces ?? {}) },
    targets: { js: { accepts: "*", compare: exact() }, ...(extra.targets ?? {}) },
    objects: { Math: { label: "Math", members: { abs: { fn: { params: ["f64"], returns: "f64" } }, floor: { fn: { params: ["f64"], returns: "f64" } } } } },
    globals: { Math: "Math" },
    library: { ...KP, ...(extra.library ?? {}) },
    slots: {
      breaks: { params: [list(ITEM, 512), "f64", "f64"], returns: list("f64", 256), space: "page", tier: "cpu" },
      measure: { params: [list(ITEM, 512)], returns: "f64", space: "page" },
      ...(extra.slots ?? {}),
    },
  });
}

/** A Grammar over a Page Layout Dialect: a `layout` whose `breaks` and `measure` take one lambda each, plus helper units. @param {any} d */
export function layoutGrammar(d) {
  return defineGrammar(d, {
    root: "layout",
    constructs: { layout: { opens: [name()], slots: {
      fn: { kind: "unit", unit: "fn" },
      breaks: { kind: "decl", args: [lambda("breaks")], once: true },
      measure: { kind: "decl", args: [lambda("measure")], once: true },
    } } },
  });
}

/**
 * Lowers one Program: lambdas by slot (source text) and helper units by name (arrow source text).
 * @param {{ breaks?: string, measure?: string, fns?: Record<string, string>, dialect?: any }} p
 */
export function lowerLayout(p) {
  const g = layoutGrammar(p.dialect ?? pageLayout());
  const record = { name: "p", ...(p.breaks ? { breaks: p.breaks } : {}), ...(p.measure ? { measure: p.measure } : {}), units: Object.entries(p.fns ?? {}).map(([n, src]) => ({ name: n, kind: "fn", src })) };
  return g.lower(record);
}

// The probe: the draft's breaker as plain JavaScript.
const INF = 10000;
/** @param {number[]} xs @param {number} i */
const at = (xs, i) => xs[i] ?? 0;
/** @param {any[]} items @param {number} b */
const isBreak = (items, b) => {
  const it = items[b];
  if (it == null) return false;
  if (it.kind === "penalty") return it.penalty < INF;
  const before = items[b - 1];
  return it.kind === "glue" && before != null && before.kind === "box";
};
/** @param {number} r @param {number} pen */
const demerits = (r, pen) => {
  const d = (1 + 100 * Math.abs(r) ** 3) ** 2;
  if (pen >= 0) return d + pen ** 2;
  if (pen > -INF) return d - pen ** 2;
  return d;
};
/** @param {any[]} items @param {number} width @param {number} tolerance @returns {number[]} */
export const probe = (items, width, tolerance) => {
  /** @type {number[]} */ const sw = [];
  /** @type {number[]} */ const sy = [];
  /** @type {number[]} */ const sz = [];
  let w = 0, y = 0, z = 0;
  for (let i = 0; i < items.length; i++) {
    sw.push(w); sy.push(y); sz.push(z);
    const it = items[i];
    if (it.kind !== "penalty") w += it.width;
    if (it.kind === "glue") { y += it.stretch; z += it.shrink; }
  }
  sw.push(w); sy.push(y); sz.push(z);
  const nodes = [{ pos: 0, demerits: 0, prev: -1 }];
  let active = [0];
  for (let b = 0; b < items.length; b++) {
    if (!isBreak(items, b)) continue;
    const it = items[b];
    const pen = it.kind === "penalty" ? it.penalty : 0;
    const tail = it.kind === "penalty" ? it.width : 0;
    /** @type {number[]} */ const keep = [];
    let best = -1, bestD = 0;
    for (const k of active) {
      const n = nodes[k];
      if (n == null) continue;
      const room = width - (at(sw, b) - at(sw, n.pos) + tail);
      const give = room >= 0 ? at(sy, b) - at(sy, n.pos) : at(sz, b) - at(sz, n.pos);
      const r = give > 0 ? room / give : room === 0 ? 0 : room > 0 ? INF : -INF;
      if (r < -1) continue;
      if (pen > -INF) keep.push(k);
      if (r <= tolerance) {
        const d = n.demerits + demerits(r, pen);
        if (best === -1 || d < bestD) { best = k; bestD = d; }
      }
    }
    if (best !== -1) { keep.push(nodes.length); nodes.push({ pos: b + 1, demerits: bestD, prev: best }); }
    active = keep;
    if (active.length === 0) return [];
  }
  let last = -1, lastD = 0;
  for (let k = 0; k < nodes.length; k++) {
    const n = nodes[k];
    if (n.pos === items.length && (last === -1 || n.demerits < lastD)) { last = k; lastD = n.demerits; }
  }
  /** @type {number[]} */ const out = [];
  let k = last;
  while (k > 0) { const n = nodes[k]; if (n == null) break; out.push(n.pos - 1); k = n.prev; }
  for (let i = 0; i < Math.floor(out.length / 2); i++) { const j = out.length - 1 - i; const t = at(out, i); out[i] = at(out, j); out[j] = t; }
  return out;
};

/**
 * A paragraph's items from word widths, as the draft's itemizer makes them (text is stage 2, so the widths come in).
 * @param {number[]} words @param {number} space
 */
export function paragraph(words, space) {
  /** @type {any[]} */
  const items = [];
  words.forEach((w, i) => {
    if (i > 0) items.push({ kind: "glue", width: space, stretch: space / 2, shrink: space / 3, penalty: 0 });
    items.push({ kind: "box", width: w, stretch: 0, shrink: 0, penalty: 0 });
  });
  items.push({ kind: "glue", width: 0, stretch: INF, shrink: 0, penalty: 0 });
  items.push({ kind: "penalty", width: 0, stretch: 0, shrink: 0, penalty: -INF });
  return items;
}

/** Word widths from a seeded generator, so every paragraph is reproducible. @param {number} seed @param {number} n */
export function words(seed, n) {
  let s = seed >>> 0;
  return Array.from({ length: n }, () => { s = (s * 1664525 + 1013904223) >>> 0; return 2 + (s % 9); });
}
