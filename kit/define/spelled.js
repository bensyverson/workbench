// What one argument spells, measured before it is matched (project/2026-11-29-shared-values-in-a-match-draft.md): a
// value is the tree you get by writing every object out at every place it is used. The measure refuses a value that
// holds itself, which has no tree, and one whose tree is past the budget, so that the matcher is handed finite trees.

import { isPlainObject } from "./tags.js";
import { isKitValue } from "./programs.js";
import { isHandle, handleInfo } from "./handles.js";

/** How many values one argument spells at most, counted as the tree it writes out: each object, list and leaf is one. */
export const VALUE_CEILING = 100000;

/** A value the measure goes into. A builder chain, a handle and a side are Proxies over an object, and are not entered. @param {unknown} x */
const entered = (x) => Array.isArray(x) || (isPlainObject(x) && !isKitValue(x));

/**
 * What a value that is not entered counts as. A handle is the record form it is kept as (match-handle.js: the object,
 * part, side, name, and member or family), so that a record, read again, never spells more than its call did.
 * @param {unknown} x
 */
function weight(x) {
  if (!isHandle(x)) return 1;
  const h = handleInfo(x);
  return h.member !== undefined || h.family ? 5 : 4;
}

/**
 * `held` (and `of`), the place where the value comes round to a value it is inside; else `count`, how many values its
 * tree holds, exact up to `ceiling` and merely past it beyond. One object used in k places counts k times and is walked
 * once. No recursion: a value may nest deeper than the stack. A plain object's own enumerable keys are walked, all of
 * them, whatever a shape takes.
 * @param {unknown} root @param {Array<string | number>} path @param {number} ceiling
 * @returns {{ held: Array<string | number>, of: Array<string | number> } | { count: number }}
 */
export function spelled(root, path, ceiling) {
  if (!entered(root)) return { count: weight(root) };
  /** @type {Map<unknown, number>} */
  const sizes = new Map();
  /** @type {Map<unknown, number>} */
  const inside = new Map();
  /** @type {Array<{ v: any, keys: string[] | null, length: number, i: number, sum: number }>} */
  const stack = [];
  const open = (/** @type {any} */ v) => {
    const keys = Array.isArray(v) ? null : Object.keys(v);
    inside.set(v, stack.length);
    stack.push({ v, keys, length: keys ? keys.length : v.length, i: 0, sum: 1 });
  };
  /** The path of the child each of the first `n` frames is at. @param {number} n */
  const down = (n) => [...path, ...stack.slice(0, n).map((f) => (f.keys ? f.keys[f.i - 1] : f.i - 1))];
  open(root);
  for (;;) {
    const top = stack[stack.length - 1];
    // every open value is part of the root's tree, so either count past the ceiling is the answer
    if (top.sum > ceiling || stack.length > ceiling) return { count: Math.max(top.sum, stack.length) };
    if (top.i === top.length) {
      stack.pop();
      inside.delete(top.v);
      sizes.set(top.v, top.sum);
      if (!stack.length) return { count: top.sum };
      stack[stack.length - 1].sum += top.sum;
      continue;
    }
    const x = top.v[top.keys ? top.keys[top.i] : top.i];
    top.i++;
    if (!entered(x)) { top.sum += weight(x); continue; }
    const at = inside.get(x);
    if (at !== undefined) return { held: down(stack.length), of: down(at) };
    const known = sizes.get(x);
    if (known !== undefined) top.sum += known;
    else open(x);
  }
}
