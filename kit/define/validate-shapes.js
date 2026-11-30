// A Grammar's named shapes (its `shapes` key), for defineGrammar's checks: the one walk over a spec that reads through
// a shape name and ends on a shape that holds itself, and D036, a named shape that cannot stop.

import { TAG, tagged, isPlainObject } from "./tags.js";

/** @import { Problem } from "./types.js" */
/** @import * as T from "./define.js" */

/**
 * What a spec or shape holds directly: a list's items, an object shape's values, a helper's own argument.
 * @param {unknown} x
 * @returns {unknown[]}
 */
function partsOf(x) {
  if (Array.isArray(x)) return x;
  const t = /** @type {any} */ (tagged(x));
  if (!t) return isPlainObject(x) ? Object.values(x) : [];
  switch (t[TAG]) {
    case "oneOf": return Array.isArray(t.of) ? t.of : [t.of];
    case "opt": case "recordOf": case "listOf": return [t.of];
    case "rest": return [t.spec];
    case "data": return [t.shape];
    default: return [];
  }
}

/**
 * Every helper value a spec list holds, at any depth: through opt, rest, data shapes and shape names. It ends on any
 * definition: a named shape is read once per walk, however many places name it, and a JavaScript object that holds
 * itself is not entered a second time (one used in two places is read at both).
 * @param {unknown} spec @param {Record<string, unknown>} shapes  the Grammar's named shapes
 * @param {(tag: T.Tagged) => void} visit
 * @param {Set<string>} [named]  the names read so far @param {Set<object>} [inside]  the objects the walk is in
 */
export function eachTag(spec, shapes, visit, named = new Set(), inside = new Set()) {
  if (typeof spec === "string") {
    if (!Object.hasOwn(shapes, spec) || named.has(spec)) return;
    named.add(spec);
    eachTag(shapes[spec], shapes, visit, named, inside);
    return;
  }
  if (spec === null || typeof spec !== "object" || inside.has(spec)) return;
  inside.add(spec);
  const t = tagged(spec);
  if (t) visit(t);
  for (const part of partsOf(spec)) eachTag(part, shapes, visit, named, inside);
  inside.delete(spec);
}

/**
 * Whether a spec or shape nests more than `most` shapes inline: the objects on one way into it, a shape name not read
 * through, and opt() and rest(), which the matcher never sees, not counted. No recursion. Each object is measured
 * once, and one met inside itself is not entered (D036 is its refusal).
 * @param {unknown} spec @param {number} most
 */
export function nestsPast(spec, most) {
  const counts = (/** @type {unknown} */ x) => { const kind = tagged(x)?.[TAG]; return kind === "opt" || kind === "rest" ? 0 : 1; };
  const holds = (/** @type {unknown} */ x) => x !== null && typeof x === "object";
  if (!holds(spec)) return false;
  /** @type {Map<unknown, number>} how many shapes a measured object nests, itself among them */
  const heights = new Map();
  /** @type {Set<unknown>} */
  const inside = new Set();
  /** @type {Array<{ x: unknown, parts: unknown[], i: number, below: number }>} */
  const stack = [];
  let above = 0;
  const open = (/** @type {unknown} */ x) => { inside.add(x); above += counts(x); stack.push({ x, parts: partsOf(x), i: 0, below: 0 }); };
  open(spec);
  while (stack.length) {
    const top = stack[stack.length - 1];
    if (above + top.below > most || stack.length > 2 * most) return true;
    if (top.i === top.parts.length) {
      stack.pop();
      inside.delete(top.x);
      above -= counts(top.x);
      const height = top.below + counts(top.x);
      heights.set(top.x, height);
      const under = stack[stack.length - 1];
      if (under) under.below = Math.max(under.below, height);
      continue;
    }
    const part = top.parts[top.i++];
    if (!holds(part) || inside.has(part)) continue;
    const known = heights.get(part);
    if (known !== undefined) top.below = Math.max(top.below, known);
    else open(part);
  }
  return false;
}

/**
 * The names a shape holds as written, not read through: all of them, or only those with nothing in between (the
 * shape itself, a oneOf's branch, what a data() wraps), where a value of the shape would be a value of the name.
 * @param {unknown} shape @param {Set<string>} names @param {boolean} bare @param {Set<string>} into @param {Set<object>} [inside]
 */
function namesIn(shape, names, bare, into, inside = new Set()) {
  if (typeof shape === "string") { if (names.has(shape)) into.add(shape); return; }
  if (shape === null || typeof shape !== "object" || inside.has(shape)) return;
  const kind = tagged(shape)?.[TAG];
  if (bare && kind !== "oneOf" && kind !== "data") return;
  inside.add(shape);
  for (const part of partsOf(shape)) namesIn(part, names, bare, into, inside);
  inside.delete(shape);
}

/**
 * Whether some value of a shape holds no further value of a name not yet known to end: an object whose required keys
 * all can, a oneOf with a branch that can, a list or a record (which may be empty; a list with a `min` needs its item).
 * @param {unknown} shape @param {Set<string>} names @param {Set<string>} ends  the names known to end
 * @param {Set<object>} [inside]
 * @returns {boolean}
 */
function canEnd(shape, names, ends, inside = new Set()) {
  if (typeof shape === "string") return !names.has(shape) || ends.has(shape);
  // an object that holds itself is D036 on its own; here it does not also stop the names around it
  if (shape === null || typeof shape !== "object" || inside.has(shape)) return true;
  inside.add(shape);
  const t = /** @type {any} */ (tagged(shape));
  const sub = (/** @type {unknown} */ x) => canEnd(x, names, ends, inside);
  const ok = !t ? Object.entries(shape).every(([k, x]) => k.endsWith("?") || sub(x))
    : t[TAG] === "oneOf" ? partsOf(t).some(sub)
    : t[TAG] === "data" ? sub(t.shape)
    : t[TAG] === "listOf" && typeof t.opts?.min === "number" && t.opts.min >= 1 ? sub(t.of)
    : true;
  inside.delete(shape);
  return ok;
}

/** Everything reached from a name along the edges. @param {Map<string, Set<string>>} edges @param {string} from */
function reach(edges, from) {
  /** @type {Set<string>} */
  const seen = new Set();
  const todo = [...(edges.get(from) ?? [])];
  for (let n = todo.pop(); n !== undefined; n = todo.pop()) {
    if (seen.has(n)) continue;
    seen.add(n);
    todo.push(...(edges.get(n) ?? []));
  }
  return seen;
}

/**
 * The named shapes that hold themselves (`recursive`), and D036 for each that cannot stop: one that is itself with
 * nothing in between, so a value of it never begins; else one of a loop none of whose values ends (a least fixpoint
 * over the names: a name ends once some value of it holds only names that end). A shape that merely holds such a
 * loop is not named, whether or not it also holds itself: the loop's own D036 is the one to fix.
 * @param {Record<string, unknown>} shapes
 * @returns {{ problems: Problem[], recursive: Set<string> }}
 */
export function cannotStop(shapes) {
  const names = new Set(Object.keys(shapes));
  /** @type {Map<string, Set<string>>} */
  const held = new Map();
  /** @type {Map<string, Set<string>>} */
  const bare = new Map();
  for (const [n, shape] of Object.entries(shapes)) {
    const all = new Set(), direct = new Set();
    namesIn(shape, names, false, all);
    namesIn(shape, names, true, direct);
    held.set(n, all);
    bare.set(n, direct);
  }
  /** @type {Set<string>} */
  const ends = new Set();
  for (let grew = true; grew;) {
    grew = false;
    for (const n of names) if (!ends.has(n) && canEnd(shapes[n], names, ends)) { ends.add(n); grew = true; }
  }
  // What each name reaches is read once, and a loop's answer once for all its names: a long loop that cannot end
  // was otherwise walked whole from every name of it, for every name of it.
  /** @type {Map<string, Set<string>>} */
  const reached = new Map();
  const holds = (/** @type {string} */ n) => { let r = reached.get(n); if (!r) reached.set(n, r = reach(held, n)); return r; };
  /** @type {Map<string, Set<string>>} */
  const endsIn = new Map();
  /**
   * Whether a name that does not end would, if every such name outside its own loop did: then it only holds a loop
   * that cannot end, and that loop's D036 is the one to fix. Its own loop is the names it reaches that reach it back.
   * @param {string} n
   */
  const endsBut = (n) => {
    let given = endsIn.get(n);
    if (!given) {
      const loop = new Set([...holds(n)].filter((m) => holds(m).has(n)));
      const all = given = new Set([...names].filter((m) => ends.has(m) || !loop.has(m)));
      for (let grew = true; grew;) {
        grew = false;
        for (const m of loop) if (!all.has(m) && canEnd(shapes[m], names, all)) { all.add(m); grew = true; }
      }
      // every name of the loop has the same loop, so the same answer
      for (const m of loop) endsIn.set(m, all);
    }
    return given.has(n);
  };
  /** @type {Problem[]} */
  const problems = [];
  /** @type {Set<string>} */
  const recursive = new Set();
  for (const n of names) {
    if (!holds(n).has(n)) continue;
    recursive.add(n);
    if (reach(bare, n).has(n)) {
      const via = [...reach(bare, n)].filter((x) => x !== n);
      problems.push({ code: "D036", path: ["shapes", n], message: `shape '${n}' is itself${via.length ? ` (through ${via.map((x) => `'${x}'`).join(", ")})` : ""}, as written or as a oneOf branch, with no key or list in between, so a value of it never begins.`, tip: `put "${n}" under a key or in listOf` });
    } else if (!ends.has(n) && !endsBut(n)) {
      problems.push({ code: "D036", path: ["shapes", n], message: `shape '${n}': every value of ${n} holds another ${n}, so no value of it ends.`, tip: `make the key optional ("<key>?"), hold it in listOf, or give its oneOf a branch without ${n}` });
    }
  }
  return { problems, recursive };
}
