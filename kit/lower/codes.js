// Lowering's diagnostic codes. The parser's are P… and S…; these are L…, and each
// diagnostic carries a one-line tip telling the author what to write instead.

/** Each code and what it means; the tests check that every one is exercised. */
export const LOWER_CODES = Object.freeze({
  L001: "A free identifier the environment does not declare, or a name read inside its own declaration",
  L002: "An unknown member",
  L003: "A type mismatch, a non-bool condition where the Dialect wants a bool, vector * vector where it multiplies by a scalar only, or a missing return",
  L004: "An effect the slot does not allow",
  L005: "A callback that is not an argument to a declared query",
  L006: "A query callback with an effect, or that assigns a local",
  L007: "A loop whose bound cannot be checked, or a recursive method or helper, in Bench (the CPU tier records them as needs)",
  L008: "A possibly-empty value used without a check",
  L009: "A dynamic property name",
  L010: "More parameters than the slot passes",
  L011: "A name argument that must be a literal, or that names nothing declared",
  L012: "A subset construct lowering does not handle yet, or an expression body where the convention wants a block; in Bench, an empty list or a change to a list (the CPU tier's heap)",
  L013: "A store to a read-only place",
  L014: "A signature lowering cannot infer, that call sites disagree on, or whose effects are unknown",
  L015: "The wrong number of arguments",
  L016: "A number literal no number type can hold: not finite (1e999), or past f32's finite range where it is an f32",
  L017: "A total changed other than by a += <number> or ++ statement, a bump used as a value, or a total read in a slot that may bump it",
  L018: "A handle the language hands a lambda (a slot parameter or global of object type, or a helper's parameter of object type) used other than as h.member, h.method(…), h(…) when callable, or passed whole as a call's argument; a callable handle passed; a sampler read used other than as a call's argument",
  L019: "A Bench slot's lambda that calls a CPU-only helper, directly or through others: the message names the chain and the first need",
  L020: "A push, pop or item store on a read-only list: one a slot or the host handed in, or a parameter a call site passes such a list",
});

/** @typedef {keyof typeof LOWER_CODES} LowerCode */

/** The owner of a program's top-level helpers in a signature key, as `Mole` is of a method: `$.name`. */
export const HELPER_OWNER = "$";

/** The one free name the language owns for text (string stage A); a Dialect's own global of the same name wins. */
export const FROM_CODES = "fromUtf16Codes";

/** The member every string has (string stage A). */
export const UTF16_CODES = "utf16Codes";

/**
 * " Did you mean 'x'?" for the closest of `names` to `name`, or "".
 * @param {string} name
 * @param {readonly string[]} names
 */
export function didYouMean(name, names) {
  let best = "", bestD = Infinity;
  for (const n of names) {
    const d = distance(name.toLowerCase(), n.toLowerCase());
    if (d < bestD) { best = n; bestD = d; }
  }
  return best && bestD <= Math.max(1, Math.ceil(name.length / 3)) ? ` Did you mean '${best}'?` : "";
}

/**
 * Levenshtein distance.
 * @param {string} a
 * @param {string} b
 */
function distance(a, b) {
  let prev = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const cur = [i];
    for (let j = 1; j <= b.length; j++) cur[j] = Math.min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    prev = cur;
  }
  return prev[b.length];
}
