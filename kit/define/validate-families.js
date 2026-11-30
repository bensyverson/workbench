// The Grammar against its Dialect's port families (D031): each family's namespace is one the Grammar declares its
// members in, and a `to` namespace's handle("in") places name one Event input at a time.

import { TAG, isPlainObject } from "./tags.js";
import { eachTag } from "./validate-shapes.js";
import { didYouMean } from "./codes.js";

/** @import * as T from "./define.js" */
/** @import { Problem } from "./types.js" */

/**
 * Every handle() spec of a Grammar, at any depth, with where it is written.
 * @param {Record<string, any>} cs @param {Record<string, unknown>} shapes
 */
function handleSpecs(cs, shapes) {
  /** @type {Array<{ path: Array<string | number>, sides: unknown[], opts: Record<string, unknown> }>} */
  const out = [];
  for (const [cn, c] of Object.entries(cs)) {
    const lists = [[["constructs", cn, "opens"], c.opens], ...Object.entries(isPlainObject(c.slots) ? c.slots : {}).map(([sn, s]) => [["constructs", cn, "slots", sn, "args"], /** @type {any} */ (s)?.args])];
    for (const [path, specs] of lists) {
      eachTag(specs, shapes, (t) => {
        if (t[TAG] !== "handle") return;
        const h = /** @type {any} */ (t);
        out.push({ path: /** @type {Array<string | number>} */ (path), sides: [h.sides].flat(), opts: isPlainObject(h.opts) ? h.opts : {} });
      });
    }
  }
  return out;
}

/**
 * @param {T.Dialect | null} dialect @param {Record<string, any>} cs @param {Record<string, unknown>} shapes
 * @param {{ declared: Set<string>, held: Set<string>, scoped: Map<string, string> }} ns  the namespaces name() and program() declare, those of program(), and those a `within` scopes
 * @param {Problem[]} out
 */
export function checkFamilies(dialect, cs, shapes, ns, out) {
  const families = dialect ? [...Object.values(dialect.seams.families.out), ...Object.values(dialect.seams.families.in)] : [];
  if (!dialect || !families.length) return;
  const handles = handleSpecs(cs, shapes);
  const bad = (/** @type {Array<string | number>} */ path, /** @type {string} */ message, /** @type {string} */ tip) => out.push({ code: "D031", path, message, tip });
  for (const f of families) {
    const what = `the ${dialect.name} Dialect's port '${f.name}', ${f.family}: "${f.of}"`;
    const known = f.family === "to" ? ns.held : ns.declared;
    if (!known.has(f.of)) {
      if (f.family === "to" && ns.declared.has(f.of)) bad(["constructs"], `${what}: '${f.of}' is declared by name(), and to takes a program() namespace, whose Programs have inputs to send to`, `take the Programs with program("${f.of}"), or write each: "${f.of}"`);
      else bad(["constructs"], `${what}: no ${f.family === "to" ? "" : "name() or "}program() of this Grammar declares '${f.of}'.${didYouMean(f.of, [...known])}`, known.size ? `${f.family}: one of ${[...known].map((n) => `"${n}"`).join(", ")}` : `declare it with a slot: args: [${f.family === "to" ? "program" : "name"}("${f.of}")]`);
      continue;
    }
    if (f.family === "each") {
      const within = ns.scoped.get(f.of);
      if (within !== undefined) bad(["constructs"], `${what}: '${f.of}' is unique only within one ${within} (name("${f.of}", { within })), so two members could share a name`, `remove within, or name another namespace`);
      continue;
    }
    const places = handles.filter((h) => h.opts.of === f.of && h.sides.includes("in"));
    if (!places.some((h) => h.opts.family !== true)) bad(["constructs"], `${what}: no handle("in", { of: "${f.of}" }) argument of this Grammar names an input, so the port could never have a member`, `take one: handle("in", { of: "${f.of}", kind: "event" })`);
    for (const h of places) {
      if (h.opts.family === true) bad(h.path, `${what}: this handle("in") place takes a family of a held ${f.of}, which names no one input, so the port would get no member for it`, `take the inputs one at a time, handle("in", { of: "${f.of}", kind: "event" }), and report a need for a family`);
      else if (h.opts.kind !== "event") bad(h.path, `${what} sends records, so every handle("in") place of '${f.of}' takes an Event input only, and this one does not ask for kind "event"`, h.sides.length > 1 && !h.sides.every((s) => s === "in" || s === "out") ? `take the inputs in a place of their own, handle("in", { of: "${f.of}", kind: "event" })` : `handle("in", { of: "${f.of}", kind: "event" })`);
    }
  }
}
