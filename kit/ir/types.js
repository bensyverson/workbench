// Operations on IR types: printing, assignability, joins, and type variables.

/** @import { Type, VecType, ScalarType } from "./ir.js" */

/**
 * The `max` of a growable list (the CPU tier): no list made in one call can outgrow the cell budget's default, which a
 * host may lower but never raise, so every consumer of a list's max (an each's bound, a length's type) holds as it is.
 */
export const GROWABLE_MAX = 10_000_000;

/** A growable list type, mutable unless `readOnly`. @param {Type} item @param {boolean} [readOnly] @returns {Type} */
export const growable = (item, readOnly = false) => ({ list: item, max: GROWABLE_MAX, grow: true, ...(readOnly ? {} : { mut: true }) });

/**
 * The enum types `widenLiterals` made from a record field's or optional's string literal: still the literals they hold
 * (so a record that holds them fits a declared enum that has them all), but open, which `absorb` widens when the lambda
 * pushes or assigns another string. A registry, not a field of the type, so no kernel carries the mark.
 * @type {WeakSet<object>}
 */
const openEnums = new WeakSet();

/** Whether `t` is an open enum (see `absorb`). @param {Type} t @returns {boolean} */
export const isOpenEnum = (t) => typeof t === "object" && openEnums.has(t);

/**
 * `t` with a string literal's type widened: a bare literal to `str` (a let, an item of a list the lambda grows), and, in
 * a record's fields and an optional, to an open enum of the literal that `absorb` widens only when another string
 * arrives, so a record never given another kind still fits the enum a slot declares for it. A list's own item is the
 * list's to widen (a list nothing changes keeps its literals).
 * @param {Type} t @param {boolean} [nested]  inside a record or an optional
 * @returns {Type}
 */
export function widenLiterals(t, nested = false) {
  if (typeof t !== "object") return t;
  if ("enum" in t) {
    if (t.declared || openEnums.has(t)) return t;
    if (!nested) return "str";
    const open = { enum: [...t.enum] };
    openEnums.add(open);
    return open;
  }
  // A type with an open enum in it is returned as it is, never copied: `absorb` that makes a field `str` replaces it in
  // the one struct (or optional) that holds it, so a copy would keep the literal after the original widened.
  if ("opt" in t) { const opt = widenLiterals(t.opt, true); return opt === t.opt ? t : { ...t, opt }; }
  if ("struct" in t) {
    const entries = Object.entries(t.struct).map(([k, v]) => /** @type {const} */ ([k, widenLiterals(v, true)]));
    return entries.every(([k, v]) => v === /** @type {any} */ (t.struct)[k]) ? t : { ...t, struct: Object.fromEntries(entries) };
  }
  return t;
}

/**
 * Widens the open enums in `want` (the type a lambda's list, let or field holds) so a value of type `got` is assignable
 * to them: another literal joins the enum, another string makes it `str`. Changes `want` in place, since every use of
 * that type is of the one list or binding. Only enums `widenLiterals` opened change; a declared enum, or a type that
 * does not fit for another reason, stays as it is and the caller's mismatch stands.
 * @param {Type} want @param {Type} got
 */
export function absorb(want, got) {
  if (typeof want !== "object" || typeof got !== "object") return;
  if ("union" in got) { for (const g of got.union) absorb(want, g); return; }
  if ("opt" in got) { absorb(want, got.opt); return; }
  /** @type {(holder: any, key: string, to: Type) => void} */
  const into = (holder, key, to) => {
    const w = holder[key];
    if (typeof w === "object" && "enum" in w && openEnums.has(w)) {
      if (to === "str") holder[key] = "str";
      else if (typeof to === "object" && "enum" in to) for (const v of to.enum) if (!w.enum.includes(v)) w.enum.push(v);
    } else absorb(w, to);
  };
  if ("opt" in want) into(want, "opt", got);
  else if ("struct" in want && "struct" in got) { for (const k of Object.keys(want.struct)) if (k in got.struct) into(want.struct, k, got.struct[k]); }
  else if ("list" in want && "list" in got && typeof want.list === "object") absorb(want.list, got.list);
}

/**
 * Whether `t` holds a growable list at any depth (a list's item, a struct's field, an optional, a union).
 * @param {Type} t @returns {boolean}
 */
export function holdsGrowable(t) {
  if (typeof t !== "object") return false;
  if ("list" in t) return t.grow === true || holdsGrowable(t.list);
  if ("opt" in t) return holdsGrowable(t.opt);
  if ("struct" in t) return Object.values(t.struct).some(holdsGrowable);
  if ("union" in t) return t.union.some(holdsGrowable);
  return false;
}

/**
 * Whether `t` is, or holds at any depth, the `unknown` item type of an empty list nothing has typed yet.
 * @param {Type} t @returns {boolean}
 */
export function holdsUnknown(t) {
  if (t === "unknown") return true;
  if (typeof t !== "object") return false;
  if ("list" in t) return holdsUnknown(t.list);
  if ("opt" in t) return holdsUnknown(t.opt);
  if ("struct" in t) return Object.values(t.struct).some(holdsUnknown);
  if ("union" in t) return t.union.some(holdsUnknown);
  return false;
}

/**
 * Whether `t` holds a mutable list at any depth: a value of it lets whoever is handed it change that list.
 * @param {Type} t @returns {boolean}
 */
export function holdsMutable(t) {
  if (typeof t !== "object") return false;
  if ("list" in t) return t.mut === true || holdsMutable(t.list);
  if ("opt" in t) return holdsMutable(t.opt);
  if ("struct" in t) return Object.values(t.struct).some(holdsMutable);
  if ("union" in t) return t.union.some(holdsMutable);
  return false;
}

/**
 * A compact, readable rendering: `Mole?`, `[Spark; 24]`, `{x: f64}`, `"a"|"b"`, a dialect's
 * vector by its name (`vec2`) and a structural one by its shape (`f32x2`).
 * @param {Type} t
 * @returns {string}
 */
export function showType(t) {
  if (typeof t === "string") return t;
  if ("enum" in t) return t.enum.map((v) => JSON.stringify(v)).join("|");
  if ("ref" in t) return t.ref;
  if ("opt" in t) {
    const inner = showType(t.opt);
    return typeof t.opt === "object" && ("union" in t.opt || "enum" in t.opt) ? `(${inner})?` : `${inner}?`;
  }
  if ("list" in t) return `[${showType(t.list)}; ${t.grow ? `growable${t.mut ? ", mutable" : ""}` : t.max === Number.MAX_SAFE_INTEGER ? "any length" : t.max}]`;
  if ("struct" in t) {
    const opt = new Set(t.optional ?? []);
    return `{${Object.entries(t.struct).map(([k, v]) => `${k}${opt.has(k) ? "?" : ""}: ${showType(v)}`).join(", ")}}`;
  }
  if ("union" in t) return t.union.map(showType).join(" | ");
  if ("obj" in t) return t.obj;
  if ("vec" in t) return t.name ?? `${t.of}x${t.vec}`;
  if ("scalar" in t) return t.scalar;
  return t.tvar;
}

/**
 * `t` as JSON with every object's keys in sorted order, so two types that differ only in the
 * order their fields were written in read the same. Arrays keep their order: a union's members
 * and an enum's values are lists.
 * @param {unknown} t
 * @returns {string}
 */
function canonical(t) {
  return JSON.stringify(t, (_, v) => (v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([x], [y]) => (x < y ? -1 : x > y ? 1 : 0))) : v));
}

/**
 * Structural equality, regardless of the order a type's fields were written in.
 * @param {Type} a
 * @param {Type} b
 */
export function sameType(a, b) {
  return a === b || canonical(a) === canonical(b);
}

/** `t` with every enum (a string literal's type) read as `str`, at any depth. @param {Type} t @returns {Type} */
function eraseEnums(t) {
  if (typeof t !== "object") return t;
  if ("enum" in t) return "str";
  return /** @type {Type} */ (JSON.parse(JSON.stringify(t, (_, v) => (v && typeof v === "object" && !Array.isArray(v) && "enum" in v ? "str" : v))));
}

/**
 * Whether `to` is `from` with some enums widened (a literal's enum to a wider one or to `str`) and nothing else: the one
 * widening a `let` may make of its value's type. `assignable` is wider than that (a mutable growable list is a plain list,
 * a value an optional), and a type that differs in any other way is not the value's type.
 * @param {Type} from @param {Type} to
 */
export function widensEnums(from, to) {
  return from === "unknown" || to === "unknown" || (assignable(from, to) && sameType(eraseEnums(from), eraseEnums(to)));
}

/**
 * Whether `to` is a type a `let` may have over a value of type `from`: its value's, with enums widened (`widensEnums`),
 * or with more of its records' keys possibly left out, as a `let` later assigned such a record has.
 * @param {Type} from @param {Type} to
 */
export function widensLet(from, to) {
  return widensEnums(from, to) || (assignable(from, to) && sameType(everyKey(eraseEnums(from)), everyKey(eraseEnums(to))));
}

/** `t` with every record, at any depth, read as having all its keys. @param {Type} t @returns {Type} */
function everyKey(t) {
  if (typeof t !== "object") return t;
  // Only a struct type's `optional` is a list; a record with a key of that name holds a type there.
  return /** @type {Type} */ (JSON.parse(JSON.stringify(t, (_, v) => (v && typeof v === "object" && "struct" in v && Array.isArray(v.optional) ? { ...v, optional: undefined } : v))));
}

/**
 * The record that stands for either of two with the same keys and key types (records among them compared the same way)
 * that differ in which keys may be left out: it may leave out whatever either may. Null for any other pair.
 * @param {Type} a @param {Type} b
 * @returns {Type | null}
 */
export function eitherOmits(a, b) {
  if (!(typeof a === "object" && typeof b === "object" && "struct" in a && "struct" in b)) return null;
  const keys = Object.keys(a.struct);
  if (keys.length !== Object.keys(b.struct).length) return null;
  /** @type {Record<string, Type>} */
  const struct = {};
  for (const k of keys) {
    if (!Object.hasOwn(b.struct, k)) return null;
    const t = sameType(a.struct[k], b.struct[k]) ? a.struct[k] : eitherOmits(a.struct[k], b.struct[k]);
    if (t === null) return null;
    struct[k] = t;
  }
  const optional = keys.filter((k) => a.optional?.includes(k) || b.optional?.includes(k));
  // Fields that are all `a`'s stay in `a`'s own object, which `absorb` widens in place.
  return { struct: keys.every((k) => struct[k] === a.struct[k]) ? a.struct : struct, ...(optional.length ? { optional } : {}) };
}

/**
 * Whether a value of type `from` may be used where `to` is expected.
 * `unknown` on either side is accepted: it marks an error already reported.
 * @param {Type} from
 * @param {Type} to
 * @returns {boolean}
 */
export function assignable(from, to) {
  if (from === "unknown" || to === "unknown" || sameType(from, to)) return true;
  if (typeof from === "object" && "union" in from) return from.union.every((f) => assignable(f, to));
  if (typeof from === "object" && "opt" in from) return assignable("null", to) && assignable(from.opt, to);
  if (typeof to === "string") return to === "str" && typeof from === "object" && "enum" in from;
  if ("union" in to) return to.union.some((m) => assignable(from, m));
  if ("opt" in to) return from === "null" || assignable(from, to.opt);
  if (typeof from === "string") return false;
  if ("enum" in to) return "enum" in from && from.enum.every((v) => to.enum.includes(v));
  if ("ref" in to) return "ref" in from && from.ref === to.ref;
  // A vector is a fixed list of its components (an array of them in JS, as a list is), so it may be read where a
  // read-only list of its number type that holds them is expected (a Dialect's 2-vector where a point's two numbers, [f64; 2], are read);
  // never where the CPU tier may change or grow the list, and never the reverse.
  if ("list" in to && "vec" in from) return from.of === to.list && from.vec <= to.max && (to.len === undefined || to.len === from.vec) && !to.mut && !to.grow && to.with === undefined;
  // A mutable list may be read where a read-only one is expected, never the reverse. And a mutable list's items are
  // of the one type both sides name: a store through a list of a wider item (a longer pair, a list where a vector is)
  // would put that item in the narrower list, which is the same array.
  if ("list" in to) return "list" in from && (to.mut ? from.mut === true && (from.list === "unknown" || to.list === "unknown" || sameType(from.list, to.list)) : assignable(from.list, to.list)) && from.max <= to.max && (to.len === undefined || from.len === to.len);
  if ("obj" in to) return "obj" in from && from.obj === to.obj;
  if ("struct" in to) {
    if (!("struct" in from)) return false;
    const may = new Set(to.optional ?? []);
    // A key `from` may leave out reads as empty, so where `to` always has the key, only a type that takes empty fits.
    const absent = new Set(from.optional ?? []);
    for (const [k, v] of Object.entries(from.struct)) if (!(k in to.struct) || !assignable(absent.has(k) && !may.has(k) ? optional(v) : v, to.struct[k])) return false;
    return Object.keys(to.struct).every((k) => k in from.struct || may.has(k));
  }
  return false;
}

/**
 * The type of a value that is either `a` or `b`: a ternary's, or a function's over its returns.
 * @param {Type} a
 * @param {Type} b
 * @returns {Type}
 */
export function join(a, b) {
  if (a === "unknown") return b;
  if (b === "unknown" || sameType(a, b)) return a;
  const empty = (/** @type {Type} */ t) => t === "null" || t === "void";
  if (empty(a)) return optional(b);
  if (empty(b)) return optional(a);
  if (typeof a === "object" && "opt" in a) return optional(join(a.opt, b));
  if (typeof b === "object" && "opt" in b) return optional(join(a, b.opt));
  if (typeof a === "object" && typeof b === "object" && "enum" in a && "enum" in b) return { enum: [...new Set([...a.enum, ...b.enum])] };
  if (assignable(a, b)) return b;
  if (assignable(b, a)) return a;
  const either = eitherOmits(a, b);
  if (either) return either;
  const members = [a, b].flatMap((t) => (typeof t === "object" && "union" in t ? t.union : [t]));
  return { union: members.filter((t, i) => members.findIndex((u) => sameType(t, u)) === i) };
}

/**
 * The one type of two values that must share one, by a closed list, or null when they do
 * not: the same type; two string literals, giving the enum of both; a dialect enum and a
 * literal that is one of its members, giving the dialect enum; a string literal or enum and
 * `str`, giving `str`; a value and null (or a possibly-empty value), giving possibly empty.
 * Dialect enums, entity and struct types join only with themselves, `void` joins with nothing, and
 * `unknown` (an error already reported) yields to the other side. Unlike `join` it never
 * falls back to a union, which is why call-site parameters and array items use it.
 * @param {Type} a
 * @param {Type} b
 * @returns {Type | null}
 */
export function strictJoin(a, b) {
  if (a === "unknown") return b;
  if (b === "unknown" || sameType(a, b)) return a;
  // A void value is not a value: it never becomes a parameter's type, not even as possibly empty.
  if (a === "void" || b === "void") return null;
  const isOpt = (/** @type {Type} */ t) => typeof t === "object" && "opt" in t;
  const inner = (/** @type {Type} */ t) => (typeof t === "object" && "opt" in t ? t.opt : t);
  if (a === "null" || b === "null" || isOpt(a) || isOpt(b)) {
    const rest = [a, b].filter((t) => t !== "null").map(inner);
    if (rest.length === 0) return "null";
    const both = rest.length === 2 ? strictJoin(rest[0], rest[1]) : rest[0];
    return both === null ? null : optional(both);
  }
  if (typeof a === "object" && typeof b === "object" && "enum" in a && "enum" in b) return joinEnums(a, b);
  // The CPU tier: a growable list joins any list of an item type that joins, growable, and mutable only when both are.
  if (typeof a === "object" && typeof b === "object" && "list" in a && "list" in b && (a.grow || b.grow)) {
    const item = strictJoin(a.list, b.list);
    return item === null ? null : growable(item, !(a.mut && b.mut));
  }
  if (a === "str" && typeof b === "object" && "enum" in b) return "str";
  if (b === "str" && typeof a === "object" && "enum" in a) return "str";
  return null;
}

/**
 * Two enums by the strict list. Enums built of string literals give the enum of every
 * member. A dialect enum is nominal: a literal enum meets it by membership (and gives it),
 * and two dialect enums join only when they have the same members.
 * @param {{ enum: string[], declared?: true }} a
 * @param {{ enum: string[], declared?: true }} b
 * @returns {Type | null}
 */
function joinEnums(a, b) {
  const within = (/** @type {string[]} */ x, /** @type {string[]} */ y) => x.every((v) => y.includes(v));
  if (a.declared && b.declared) return within(a.enum, b.enum) && within(b.enum, a.enum) ? a : null;
  if (a.declared) return within(b.enum, a.enum) ? a : null;
  if (b.declared) return within(a.enum, b.enum) ? b : null;
  return { enum: [...new Set([...a.enum, ...b.enum])].sort() };
}

/**
 * A dialect's enum: a closed set the dialect declares (sprite names, choice options,
 * buttons, an entity's kind). Marked `declared`, which is how it differs from the enum of
 * a string literal; see `strictJoin`.
 * @param {string[]} values
 * @returns {Type}
 */
export function dialectEnum(values) {
  return { enum: values, declared: true };
}

/**
 * The type of `list[i]`: the item type when `i` is a constant position below the list's exact
 * length (`len`, recorded only for array literals), otherwise the item type made possibly empty.
 * @param {{ list: Type, len?: number }} list
 * @param {number | null} i the index when it is a constant, else null
 * @returns {Type}
 */
export function itemAt(list, i) {
  const known = i !== null && Number.isInteger(i) && i >= 0 && list.len !== undefined && i < list.len;
  return known ? list.list : optional(list.list);
}

/**
 * `t`, made possibly empty.
 * @param {Type} t
 * @returns {Type}
 */
export function optional(t) {
  if (t === "null" || t === "void" || t === "unknown" || (typeof t === "object" && "opt" in t)) return t;
  return { opt: t };
}

/**
 * Binds type variables in `param` by matching it against `arg`. Returns false on a mismatch.
 * @param {Type} param
 * @param {Type} arg
 * @param {Map<string, Type>} bound
 * @returns {boolean}
 */
export function unify(param, arg, bound) {
  if (arg === "unknown") return true;
  if (typeof param === "object" && "tvar" in param) {
    const prior = bound.get(param.tvar);
    if (!prior) { bound.set(param.tvar, arg); return true; }
    return assignable(arg, prior);
  }
  if (typeof param === "object" && typeof arg === "object") {
    if ("list" in param && "list" in arg) return unify(param.list, arg.list, bound);
    if ("opt" in param) return unify(param.opt, "opt" in arg ? arg.opt : arg, bound);
  }
  return assignable(arg, substitute(param, bound));
}

/**
 * `t` with its type variables replaced by their bindings (`unknown` when unbound).
 * @param {Type} t
 * @param {Map<string, Type>} bound
 * @returns {Type}
 */
export function substitute(t, bound) {
  if (typeof t === "string") return t;
  if ("tvar" in t) return bound.get(t.tvar) ?? "unknown";
  if ("opt" in t) return optional(substitute(t.opt, bound));
  if ("list" in t) return { ...t, list: substitute(t.list, bound) };
  if ("union" in t) return { union: t.union.map((m) => substitute(m, bound)) };
  if ("struct" in t) return { ...t, struct: Object.fromEntries(Object.entries(t.struct).map(([k, v]) => [k, substitute(v, bound)])) };
  return t;
}

/**
 * A dialect's vector type: `name` over a structural shape of `n` components of `of`. Nominal,
 * as a dialect's enum is: two dialect vectors with the same shape (`vec3`, `color`) are different
 * types, and neither is the structural vector of its shape, so no join, assignment or operator
 * mixes them.
 * @param {string} name
 * @param {2 | 3 | 4} n
 * @param {"f32" | "f64"} of
 * @returns {VecType}
 */
export function dialectVector(name, n, of) {
  return { vec: n, of, name };
}

/**
 * The vector type `t` is, or null.
 * @param {Type} t
 * @returns {VecType | null}
 */
export function vectorOf(t) {
  return typeof t === "object" && "vec" in t ? t : null;
}

/**
 * A Dialect's nominal scalar: `name` stored as an `of` (f64). Nominal, as a dialect's vector is: two
 * scalars of different names (`date`, `stamp`) are different types, and neither is an f64, so no join,
 * assignment or operator mixes them. Only the compares and `eq`/`ne` take it, with its own kind.
 * @param {string} name
 * @param {"f64"} of
 * @returns {ScalarType}
 */
export function dialectScalar(name, of) {
  return { scalar: name, of };
}

/**
 * The nominal scalar type `t` is, or null.
 * @param {Type} t
 * @returns {ScalarType | null}
 */
export function namedScalar(t) {
  return typeof t === "object" && "scalar" in t ? t : null;
}

/**
 * The largest whole number a counter of number type `t` counts to by ones without skipping or
 * stalling: 2^53 - 1 for an f64 and 2^24 - 1 for an f32 (`i + 1` of 2^24 is 2^24 again, so a
 * bound past it is never reached).
 * @param {Type} t
 * @returns {number}
 */
export function exactLimit(t) {
  return t === "f32" ? 2 ** 24 - 1 : Number.MAX_SAFE_INTEGER;
}

/**
 * Whether `t` can type the length of a list of at most `max` items: an f64 always, an f32 while every whole number to
 * `max` is exact in it (to 2^24). Lowering types a length as the Dialect's number type when this holds, else f64.
 * @param {Type} t
 * @param {number} max
 */
export function holdsLength(t, max) {
  return t === "f64" || (t === "f32" && max <= 2 ** 24);
}

/**
 * The number types `t` holds at any depth (an item of a list, a field of a struct, a member of a
 * union or of a possibly-empty value), as sorted names: "f32", "f64", and each vector or nominal
 * scalar type's structural key. Reads a malformed type as holding none, for the verifier.
 * @param {unknown} t
 * @returns {string[]}
 */
function numberLeaves(t) {
  if (t === "f32" || t === "f64") return [t];
  if (typeof t !== "object" || t === null) return [];
  const o = /** @type {Record<string, unknown>} */ (t);
  if ("vec" in o || "scalar" in o) return [canonical(o)];
  if ("opt" in o) return numberLeaves(o.opt);
  if ("list" in o) return numberLeaves(o.list);
  if ("struct" in o) return typeof o.struct === "object" && o.struct !== null ? Object.values(o.struct).flatMap(numberLeaves) : [];
  if ("union" in o) return Array.isArray(o.union) ? o.union.flatMap(numberLeaves) : [];
  return [];
}

/**
 * Whether a union of `members` mixes number types, which never mix: some member is or holds an
 * f32, a vector or a nominal scalar (at any depth), and the members do not all hold the same number types. Two
 * lists of f32 that differ only in length are no mix; a list of f32 and a list of f64 are.
 * @param {unknown[]} members
 * @returns {boolean}
 */
export function mixesNumbers(members) {
  const sets = members.map((m) => [...new Set(numberLeaves(m))].sort().join("|"));
  const wide = members.some((m) => numberLeaves(m).some((n) => n !== "f64"));
  return wide && sets.some((x) => x !== sets[0]);
}
