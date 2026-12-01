// String stage A, differentially (project/2026-12-01-strings-design-draft.md, sections 3.1 and 6): the interpreter and the
// emitted JS give the same values, count the same steps and cells (one cell per code unit made), and trap the same way
// for `s.utf16Codes()` and `fromUtf16Codes(xs, a, b)`. The values are held to JavaScript's own (charCodeAt, fromCharCode).
import { test } from "node:test";
import assert from "node:assert/strict";
import { run } from "../../../interp/index.js";
import { emitKernel, emitHelpers, instantiate, withBudget, usage } from "../index.js";
import { lowerText, errorsOf, kernelsOf } from "../../../define/test/text-layout.js";

/** Lowers one lambda of a text Dialect and makes both runners. @param {Parameters<typeof lowerText>[0]} p */
function both(p) {
  const low = lowerText(p);
  assert.deepEqual(errorsOf(low), []);
  const { kernel, helpers } = kernelsOf(low);
  const fn = instantiate(emitKernel(kernel), emitHelpers(Object.values(helpers).map((k) => emitKernel(k))));
  return {
    /** @param {any[]} args @param {{ steps?: number, cells?: number }} [limits] */
    interp: (args, limits = {}) => {
      const meter = { steps: 0, cells: 0 };
      const value = run(kernel, args, { helpers, globals: {}, meter, ...(limits.steps ? { maxSteps: limits.steps } : {}), ...(limits.cells ? { maxCells: limits.cells } : {}) });
      return { value, steps: meter.steps, cells: meter.cells };
    },
    /** @param {any[]} args @param {{ steps?: number, cells?: number }} [limits] */
    js: (args, limits = {}) => {
      const value = withBudget(limits, () => fn(...args));
      const u = usage();
      return { value, steps: u.steps, cells: u.cells };
    },
  };
}

/** The trap a call threw. @param {() => unknown} f */
function trapOf(f) {
  try { f(); } catch (e) {
    const t = /** @type {any} */ (e).trap;
    assert.ok(t, `threw without a trap: ${/** @type {Error} */ (e).message}`);
    return t;
  }
  assert.fail("did not trap");
}

/** Both runners agree, and the result is `want`; returns the shared figures. @param {ReturnType<typeof both>} b @param {any[]} args @param {unknown} want */
function agree(b, args, want) {
  const a = b.interp(args);
  const j = b.js(args);
  assert.deepEqual(a.value, want, "interpreter");
  assert.deepEqual(j, a, "emitted JS: value, steps and cells");
  return a;
}

const TEXTS = ["", "abc", "héllo wörld", "a😀b", "x\ud800y", "﻿bom", "tab\tnl\n"];
const units = (/** @type {string} */ s) => Array.from({ length: s.length }, (_, i) => s.charCodeAt(i));

test("s.utf16Codes() is the string's UTF-16 code units, one cell per unit, surrogate pairs as two", () => {
  const b = both({ scan: "(s) => s.utf16Codes()" });
  for (const s of TEXTS) {
    const r = agree(b, [s], units(s));
    assert.equal(r.cells, s.length, JSON.stringify(s));
    assert.equal(r.steps, 1, "a call is one step");
  }
  assert.equal(units("a😀b").length, 4);
});

test("fromUtf16Codes(xs, a, b) builds xs[a..b); a missing b is the end; the cell count is the length made", () => {
  const cs = units("héllo, 😀 world");
  for (const [a, z] of [[0, cs.length], [1, 4], [5, 5], [cs.length, cs.length], [0, 0], [7, 9]]) {
    const r = agree(both({ label: `(cs) => fromUtf16Codes(cs, ${a}, ${z})` }), [cs], String.fromCharCode(...cs.slice(a, z)));
    assert.equal(r.cells, z - a);
  }
  const rest = agree(both({ label: "(cs) => fromUtf16Codes(cs, 3)" }), [cs], String.fromCharCode(...cs.slice(3)));
  assert.equal(rest.cells, cs.length - 3);
});

test("each item wraps as String.fromCharCode takes it (to an unsigned 16-bit integer)", () => {
  const odd = [65, 65536 + 66, 0x1f600, -1, 67.9, NaN, 1e10, -65536, 2 ** 53];
  agree(both({ label: "(cs) => fromUtf16Codes(cs, 0)" }), [odd], String.fromCharCode(...odd));
});

test("a lone surrogate round-trips; a string longer than any argument spread survives (chunked build)", () => {
  const b = both({ label: "(cs) => fromUtf16Codes(cs, 0)" });
  agree(b, [units("x\ud800y\udc00")], "x\ud800y\udc00");
  const long = Array.from({ length: 300_000 }, (_, i) => 32 + (i % 90));
  const r = b.js([long]);
  assert.equal(r.value, long.map((c) => String.fromCharCode(c)).join(""));
  assert.equal(r.cells, long.length);
  assert.equal(b.interp([long]).value, r.value);
});

test("a range outside 0 <= a <= b <= xs.length traps `index`, at the same span in both", () => {
  const cs = units("abcde");
  const bad = [[-1, 2], [3, 2], [0, 6], [6, 6], [0.5, 2], [0, 2.5]];
  for (const [a, z] of bad) {
    const b = both({ label: `(cs) => fromUtf16Codes(cs, ${a}, ${z})` });
    const x = trapOf(() => b.interp([cs]));
    assert.equal(x.kind, "index", `${a}, ${z}`);
    assert.deepEqual(trapOf(() => b.js([cs])), x, `${a}, ${z}`);
  }
  const rest = both({ label: "(cs) => fromUtf16Codes(cs, 6)" });
  assert.equal(trapOf(() => rest.interp([cs])).kind, "index", "a start past the end, b omitted");
  assert.deepEqual(trapOf(() => rest.js([cs])), trapOf(() => rest.interp([cs])));
  assert.equal(both({ label: "(cs) => fromUtf16Codes(cs, 5, 5)" }).interp([cs]).value, "", "a == b == length is the empty string");
});

test("the cell budget traps at the same node, kind cells, before the list or string is made", () => {
  const sc = both({ scan: "(s) => s.utf16Codes()" });
  const a = trapOf(() => sc.interp(["abcdef"], { cells: 5 }));
  assert.equal(a.kind, "cells");
  assert.deepEqual(trapOf(() => sc.js(["abcdef"], { cells: 5 })), a);
  assert.equal(sc.interp(["abcde"], { cells: 5 }).cells, 5, "exactly the budget is fine");
  const fr = both({ label: "(cs) => fromUtf16Codes(cs, 0)" });
  const f = trapOf(() => fr.interp([units("abcdef")], { cells: 5 }));
  assert.equal(f.kind, "cells");
  assert.deepEqual(trapOf(() => fr.js([units("abcdef")], { cells: 5 })), f);
});

test("a scan: digits to numbers, a counted loop over the codes; steps and cells agree", () => {
  const src = "(s) => { const cs = s.utf16Codes(); const out = []; let n = 0; let inNum = false; for (let i = 0; i < cs.length; i++) { const c = cs[i]; if (c >= 48 && c <= 57) { n = n * 10 + (c - 48); inNum = true; } else { if (inNum) out.push(n); n = 0; inNum = false; } } if (inNum) out.push(n); return out; }";
  const b = both({ scan: src });
  const ref = (/** @type {string} */ s) => (s.match(/\d+/g) ?? []).map(Number);
  for (const s of ["", "12 345, 6", "no digits", "9x10y", "1😀2"]) {
    const r = agree(b, [s], ref(s));
    assert.equal(r.steps, 1 + s.length, "a call and one step per code unit");
    assert.equal(r.cells, s.length + ref(s).length, "the codes, then each number pushed");
  }
});

test("word layout: a word's width from an advance table by code, kerning pairs by neighbors (a non-game leg)", () => {
  const src = "(s, adv) => { const cs = s.utf16Codes(); let w = 0; for (let i = 0; i < cs.length; i++) { w += adv[cs[i]] ?? 0; if (i > 0) { const prev = cs[i - 1] ?? 0; w -= prev === 84 && cs[i] === 111 ? 1.5 : 0; } } return w; }";
  const b = both({ width: src });
  const adv = Array.from({ length: 128 }, (_, i) => 4 + (i % 7) * 0.5);
  const ref = (/** @type {string} */ s) => { let w = 0; for (let i = 0; i < s.length; i++) { w += adv[s.charCodeAt(i)] ?? 0; if (i > 0 && s[i - 1] === "T" && s[i] === "o") w -= 1.5; } return w; };
  for (const s of ["", "Hello", "To", "Total", "ünï"]) assert.equal(agree(b, [s, adv], ref(s)).cells, s.length);
});

test("a rebuilt string equals the original: scan, then fromUtf16Codes of a slice, in a helper", () => {
  const fns = { slice: "(s, a, z) => fromUtf16Codes(s.utf16Codes(), a, z)" };
  const b = both({ label: "(cs) => slice(fromUtf16Codes(cs, 0), 1, 4)", fns });
  const cs = units("héllo");
  const r = agree(b, [cs], "éll");
  assert.equal(r.cells, cs.length + cs.length + 3, "the string made, its codes, the slice");
});
