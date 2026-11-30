// A oneOf whose forms differ only in who holds what they name (D011): two handle() forms of different `of`, or two
// ref() forms of different program() namespaces. The matcher takes the first form a value fits by its shape, and which
// Program is held where is known only once the whole Program is, so the later form could never be taken.

import { TAG, tagged, isPlainObject } from "./tags.js";

/**
 * What two forms share: null when no one value fits both by its shape; else the two holders' names where they differ
 * in nothing but those (`apart`), or null where they name one holder.
 * @typedef {{ apart: [string, string] | null } | null} Overlap
 */

/** The shape behind a name and a data(). @param {unknown} s @param {Record<string, unknown>} shapes @returns {any} */
function plain(s, shapes) {
  for (const seen = new Set(); !seen.has(s); ) {
    seen.add(s);
    if (typeof s === "string" && Object.hasOwn(shapes, s)) s = shapes[s];
    else if (tagged(s)?.[TAG] === "data") s = /** @type {any} */ (s).shape;
    else break;
  }
  return s;
}

/**
 * @param {unknown} x @param {unknown} y @param {Record<string, unknown>} shapes @param {Set<string>} held
 * @param {Array<[unknown, unknown]>} [inside]  the pairs being compared, so named shapes that hold themselves end
 * @returns {Overlap}
 */
function overlap(x, y, shapes, held, inside = []) {
  const a = plain(x, shapes), b = plain(y, shapes);
  if (a === b || inside.some(([i, j]) => i === a && j === b)) return { apart: null };
  const ta = tagged(a)?.[TAG], tb = tagged(b)?.[TAG];
  if (ta !== tb) return null;
  if (ta === "handle") {
    const sides = (/** @type {any} */ h) => [h.sides].flat();
    const ka = a.opts?.kind, kb = b.opts?.kind;
    // a family handle and a member handle are two values, and no one handle is both
    if (!sides(a).some((s) => sides(b).includes(s)) || (ka !== undefined && kb !== undefined && ka !== kb) || !a.opts?.family !== !b.opts?.family) return null;
    return { apart: a.opts?.of !== b.opts?.of ? [a.opts?.of, b.opts?.of] : null };
  }
  // a ref of a plain name() namespace is told by its text at the call, as it always was
  if (ta === "ref") return { apart: a.ns !== b.ns && held.has(a.ns) && held.has(b.ns) ? [a.ns, b.ns] : null };
  const deeper = (/** @type {unknown} */ i, /** @type {unknown} */ j) => overlap(i, j, shapes, held, [...inside, [a, b]]);
  if (ta === "listOf" || ta === "recordOf") return deeper(a.of, b.of);
  if (isPlainObject(a) && isPlainObject(b)) {
    const keys = Object.keys(a);
    if (keys.length !== Object.keys(b).length || !keys.every((k) => Object.hasOwn(b, k))) return null;
    const each = keys.map((k) => deeper(a[k], b[k]));
    return each.every(Boolean) ? { apart: each.find((o) => o?.apart)?.apart ?? null } : null;
  }
  return null;
}

/**
 * The first two forms of a oneOf, those of a oneOf among them included, that differ only in who holds what they name.
 * @param {unknown[]} forms @param {Record<string, unknown>} shapes @param {Set<string>} held  the Grammar's program() namespaces
 * @returns {[string, string] | null}
 */
export function holderOnly(forms, shapes, held) {
  const seen = new Set();
  const flat = (/** @type {unknown} */ s) => {
    const p = plain(s, shapes);
    if (tagged(p)?.[TAG] !== "oneOf") return [p];
    if (seen.has(p)) return [];
    seen.add(p);
    return /** @type {any} */ (p).of.flatMap(flat);
  };
  const all = forms.flatMap(flat);
  for (let i = 0; i < all.length; i++) {
    for (let j = i + 1; j < all.length; j++) {
      const apart = overlap(all[i], all[j], shapes, held)?.apart;
      if (apart) return apart;
    }
  }
  return null;
}
