// The harness's own Dialect: one slot per entry, typed by the signature, with ECMAScript's Math, three Number
// predicates, Infinity and NaN declared. A package has no library files in Bench yet, so an entry is a slot whose
// lambda (written here, not by the leg) calls the leg's top-level function of the entry's name.
import { defineDialect, exact, list, opt, struct, union, enumOf } from "../../../kit/define/index.js";
import { tagged, TAG } from "../../../kit/define/tags.js";

/** @import { Signature } from "./spec.js" */
/** @typedef {"bench" | "cpu"} Tier */
/** @typedef {"f64" | "f32"} Num */

const ONE = ["abs", "acos", "acosh", "asin", "asinh", "atan", "atanh", "cbrt", "ceil", "cos", "cosh", "exp", "expm1", "floor", "fround", "log", "log10", "log1p", "log2", "round", "sign", "sin", "sinh", "sqrt", "tan", "tanh", "trunc", "clz32"];
const TWO = ["atan2", "pow", "imul"];
const ANY = ["max", "min", "hypot"];
const CONSTANTS = ["PI", "E", "LN2", "LN10", "LOG2E", "LOG10E", "SQRT2", "SQRT1_2"];
const PREDICATES = ["isFinite", "isInteger", "isNaN"];

/** What a lambda's free names mean at run time. */
export const GLOBALS = Object.freeze({ Math, Number, Infinity, NaN });

/** A signature that is lowered is a declared or a proposed one, never an entry's absent one. @param {Signature} s */
const declared = (s) => /** @type {Array<[string, unknown]>} */ (s.params);

/** @param {Num} n */
const math = (n) => ({
  label: "Math",
  members: Object.fromEntries([
    ...CONSTANTS.map((c) => [c, n]),
    ...ONE.map((f) => [f, { fn: { params: [n], returns: n } }]),
    ...TWO.map((f) => [f, { fn: { params: [n, n], returns: n } }]),
    ...ANY.map((f) => [f, { fn: { params: [n, n], rest: n, returns: n } }]),
  ]),
});

/** @param {Num} n */
const number = (n) => ({ label: "Number", members: Object.fromEntries(PREDICATES.map((f) => [f, { fn: { params: [n], returns: "bool" } }])) });

/**
 * A signature type with every f64 made an f32.
 * @param {unknown} t @returns {any}
 */
export function toF32(t) {
  if (t === "f64") return "f32";
  const h = /** @type {any} */ (tagged(t));
  if (!h) return t;
  if (h[TAG] === "list") return list(toF32(h.of), h.max);
  if (h[TAG] === "opt") return opt(toF32(h.of));
  if (h[TAG] === "struct") return struct(Object.fromEntries(Object.entries(h.fields).map(([k, v]) => [k, toF32(v)])), h.options);
  if (h[TAG] === "union") return union(...h.of.map(toF32));
  if (h[TAG] === "enum") return enumOf(h.values ?? h.of);
  return t;
}

/**
 * The environment a set of entries lowers in, each entry's slot in its tier.
 * @param {Record<string, { signature: Signature, tier: Tier }>} entries
 * @param {Num} [num]
 */
export function environment(entries, num = "f64") {
  const type = (/** @type {unknown} */ t) => (num === "f32" ? toF32(t) : t);
  const slots = Object.fromEntries(Object.entries(entries).map(([name, e]) => [name, {
    params: declared(e.signature).map(([, t]) => type(t)),
    returns: type(e.signature.returns),
    space: "pure",
    ...(e.tier === "cpu" ? { tier: "cpu" } : {}),
  }]));
  const dialect = defineDialect(/** @type {any} */ ({
    name: "benchPort",
    numberType: num,
    text: () => "",
    spaces: { pure: { pure: true } },
    targets: { js: { accepts: "*", compare: exact() } },
    objects: { Math: math(num), Number: number(num) },
    globals: { Math: "Math", Number: "Number", Infinity: num, NaN: num },
    slots,
  }));
  const env = dialect.environment({ name: "port" });
  env.checkAllHelpers = true;
  return env;
}

/**
 * The lambda that stands in an entry's slot.
 * @param {string} name @param {Signature} signature @param {string} [calls]  the leg's function, when not the entry's name
 */
export function wrapper(name, signature, calls = name) {
  const args = declared(signature).map((_, i) => `wb_a${i}`).join(", ");
  return { src: `(${args}) => ${calls}(${args})`, slot: { id: `entry.${name}`, kind: name, on: "port" } };
}
