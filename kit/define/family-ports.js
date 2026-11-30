// What `each`, `to` and `declared` may be on a port, before and after its seam is read (D024; ports.js does the
// rest of a port). A port with members is a family, kept apart from the Dialect's ports: nothing that takes a port
// may take a family for one.

const IDENT = /^[A-Za-z_$][\w$]*$/;

/** @typedef {{ key: string, message: string, tip: string }} Malformed */

/** @param {unknown} v */
const show = (v) => { try { return JSON.stringify(v) ?? String(v); } catch { return String(v); } };

/**
 * What the family keys of a declaration alone get wrong, or null.
 * @param {"out" | "in"} side @param {Record<string, unknown>} p
 * @returns {Malformed | null}
 */
export function familyKeys(side, p) {
  const bad = (/** @type {string} */ key, /** @type {string} */ message, /** @type {string} */ tip) => ({ key, message, tip });
  for (const key of ["each", "to"]) {
    const v = p[key];
    if (v !== undefined && (typeof v !== "string" || !IDENT.test(v))) return bad(key, `: ${key} is the name of a namespace of the Grammar, not ${show(v)}`, `${key}: "<ns>"`);
  }
  if (p.each !== undefined && p.to !== undefined) return bad("to", " has both each and to; a port's members come from one of them", "remove one");
  if (side === "in" && p.to !== undefined) return bad("to", ": only an output takes to; a family of inputs is each", 'each: "<ns>"');
  if (p.to !== undefined && p.seam !== undefined) return bad("seam", " has to, so it has no seam: each member's seam is the seam of the input it names", "remove seam");
  if (p.declared === undefined) return null;
  if (side === "in") return bad("declared", ": only a value output is declared", "remove declared");
  if (typeof p.declared !== "function") return bad("declared", `: declared is a function of the built record, (record) => <value>, not ${show(p.declared)}`, "declared: (record) => <value>");
  if (p.from !== undefined) return bad("from", " has both declared and from; a value comes from the Program's record or from the run's state", "remove one");
  if (p.each !== undefined || p.to !== undefined) return bad("declared", ": a value output with members is not built", "declare one value output, with a list or a record seam");
  return null;
}

/**
 * What a family or a declared output gets wrong once its seam is read, or null.
 * @param {"out" | "in"} side @param {Record<string, unknown>} p @param {boolean} event  whether the seam is an Event
 * @returns {Malformed | null}
 */
export function familySeam(side, p, event) {
  const bad = (/** @type {string} */ key, /** @type {string} */ message, /** @type {string} */ tip) => ({ key, message, tip });
  if (p.declared !== undefined && event) return bad("seam", ": a declared output is a value, and this seam is an Event", "give it a value seam, or remove declared and let a runtime push it");
  if (p.each === undefined) return null;
  if (side === "out" && !event) return bad("each", ": a value output with members is not built", "make it an Event output, or declare one value output with a list or a record seam");
  for (const key of ["record", "type"]) if (side === "in" && p[key] !== undefined) return bad(key, `: a lambda cannot read a family's input, so it has no ${key}`, `remove ${key}, and hand a Kernel what it needs as an argument`);
  return null;
}
