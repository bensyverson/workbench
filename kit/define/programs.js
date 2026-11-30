// A Program as a value another Program holds (project/2026-11-29-stage-2-build-plan.md): how a builder chain is told
// from any other value, and `ctx.programs`, what a check may read of the Programs its own Program holds. A holder
// reads what the held Program's language declares (its ports as data, its frames, its params, its views) and never
// the held Program's record. Every read by a name that is not there is refused with the names there are (D037): a
// check that got `undefined` would take a branch silently.

import { describe } from "./tags.js";
import { isHandle, isSide, handleText, viewsOf } from "./handles.js";
import { callSite } from "./site.js";
import { didYouMean } from "./codes.js";
import { printSeam, valueProblem } from "../seam/index.js";

/** @import * as T from "./define.js" */
/** @import { Seam } from "../seam/seam.js" */
/** @import { Loc } from "../parse/ast.js" */

/** The key a builder answers with its Program. */
export const PROGRAM = Symbol("program");

/**
 * What a held Program tells its holder: its opening name, its Dialect, and the params it declares so far.
 * @typedef {{ heldName(): string, g: { dialect: T.Dialect, def: object }, declared(): Map<string, unknown> }} Held
 */

/**
 * The Program behind a builder, or undefined for anything else.
 * @param {unknown} b
 * @returns {any}
 */
export const programOf = (b) => (b !== null && typeof b === "object" ? /** @type {any} */ (b)[PROGRAM] : undefined);

/**
 * A short description of an argument value for a message: a builder chain, a handle and a side by what they are (each
 * is a Proxy that would read as "an object").
 * @param {unknown} v
 */
export function describeValue(v) {
  const p = /** @type {Held | undefined} */ (programOf(v));
  if (p) return `a Program (the builder chain of ${p.g.dialect.name} '${p.heldName()}')`;
  if (isHandle(v)) return `a handle (${handleText(v)})`;
  if (isSide(v)) return "one side of a Program (all its handles, not one of them)";
  return describe(v);
}

/** Whether a value is a builder chain, a handle or a side: a Proxy over an object that no data shape takes. @param {unknown} v */
export const isKitValue = (v) => programOf(v) !== undefined || isHandle(v) || isSide(v);

/** The parsed seam behind each port and field of `ctx.programs`, for seamProblem. @type {WeakMap<object, Seam>} */
const SEAMS = new WeakMap();
/** Each Dialect's ports and frames as data, made once. @type {WeakMap<object, { out: Record<string, object>, in: Record<string, object>, frame: Record<string, object> }>} */
const DECLARED = new WeakMap();

/** A record seam's fields as data. @param {Seam & { kind: "record" }} rec */
function fieldsOf(rec) {
  return Object.fromEntries(Object.entries(rec.fields).map(([k, f]) => {
    const d = rec.defaults && Object.hasOwn(rec.defaults, k) ? rec.defaults[k] : undefined;
    const field = { type: printSeam(f), ...(d !== undefined ? { default: Array.isArray(d) ? Object.freeze([...d]) : d } : {}), ...(f.kind === "enum" ? { options: Object.freeze([...f.values]) } : {}) };
    SEAMS.set(field, f);
    return [k, field];
  }));
}

/** A port as data: its seam as text, whether it is an Event or a value port, a record seam's fields, its note. @param {{ seam: Seam, seamText: string, note: string | null }} p */
function portOf(p) {
  const rec = p.seam.kind === "event" ? p.seam.of : p.seam;
  const port = { seam: p.seamText, kind: p.seam.kind === "event" ? "event" : "value", ...(rec.kind === "record" ? { fields: fieldsOf(rec) } : {}), note: p.note ?? "" };
  SEAMS.set(port, p.seam);
  return port;
}

/** @param {T.Dialect} dialect */
function declaredBy(dialect) {
  let d = DECLARED.get(dialect);
  if (!d) {
    const s = /** @type {any} */ (dialect.seams ?? { out: {}, in: {}, frames: {} });
    const side = (/** @type {Record<string, any>} */ ports) => Object.fromEntries(Object.entries(ports).map(([n, p]) => [n, portOf(p)]));
    DECLARED.set(dialect, d = { out: side(s.out), in: side(s.in), frame: Object.fromEntries(Object.entries(/** @type {Record<string, any>} */ (s.frames)).map(([n, f]) => [n, { dims: f.dims }])) });
  }
  return d;
}

/** A refusal of a read by a name that is not there: thrown into the check, which stops. */
export class StrictRead extends Error {}

/** Names a runtime or a test library probes on any object: answered with nothing, not refused. */
const QUIET = new Set(["then", "toJSON", "inspect", "asymmetricMatch", "nodeType", "$$typeof", "constructor", "valueOf", "toString"]);

/**
 * A read-only view of plain data in which a read by a name that is not there is refused: `report` records the
 * refusal and gives the error to throw. Listing (Object.keys), `in` and JSON.stringify are not reads by name.
 * @param {Record<string, any>} target @param {string} path  how a message names it: `ctx.programs.<part>.in`
 * @param {(path: string, name: string, names: string[]) => Error} report
 * @returns {any}
 */
function strict(target, path, report) {
  /** @type {Map<string, unknown>} */
  const views = new Map();
  const view = new Proxy(target, {
    get(t, prop) {
      if (typeof prop === "symbol") return Reflect.get(t, prop);
      if (Object.hasOwn(t, prop)) {
        const v = t[prop];
        if (v === null || typeof v !== "object" || Array.isArray(v)) return v;
        if (!views.has(prop)) views.set(prop, strict(v, `${path}.${prop}`, report));
        return views.get(prop);
      }
      if (QUIET.has(prop)) return undefined;
      throw report(path, prop, Object.keys(t));
    },
    set() { return false; },
    defineProperty() { return false; },
    deleteProperty() { return false; },
  });
  const seam = SEAMS.get(target);
  if (seam) SEAMS.set(view, seam);
  return view;
}

/**
 * `ctx.programs` for one check: each held Program by its name, as `{ name, dialect, out, in, frame, param, view }`.
 * @param {Held[]} held  the Programs this check may read
 * @param {(d: { code: string, message: string, tip: string, file: string, loc: Loc }) => void} push  takes the D037 of a read by a missing name
 */
export function programsView(held, push) {
  /** @type {Record<string, object>} */
  const parts = {};
  for (const p of held) {
    const d = declaredBy(p.g.dialect);
    const params = Object.fromEntries([...p.declared()].map(([n, decl]) => [n, decl !== null && typeof decl === "object" ? structuredClone(decl) : decl]));
    Object.defineProperty(parts, p.heldName(), { value: { name: p.heldName(), dialect: p.g.dialect.name, out: d.out, in: d.in, frame: d.frame, param: params, view: Object.fromEntries(Object.entries(viewsOf(p.g.def) ?? {}).map(([n, v]) => [n, { ...v }])) }, enumerable: true, writable: true, configurable: true });
  }
  return strict(parts, "ctx.programs", (path, name, names) => {
    const at = callSite();
    const message = `a check reads ${path}.${name}, and ${path} has no '${name}'.${didYouMean(name, names)} ${names.length ? `It has: ${names.join(", ")}` : "It has nothing"}.`;
    push({ code: "D037", message, tip: `read only a name that is there: list them with Object.keys(${path}), or test a key that only some have with "${name}" in ${path}`, file: at.file, loc: at.loc });
    return new StrictRead(`D037 ${message}`);
  });
}

/**
 * Why a value does not fit a port or a field read from `ctx.programs`, or null: an Event port is judged as one of its
 * records (a field with a default may be left out), any other port or field as its own type.
 * @param {unknown} portOrField @param {unknown} value
 * @returns {string | null}
 */
export function seamProblem(portOrField, value) {
  const seam = portOrField !== null && typeof portOrField === "object" ? SEAMS.get(portOrField) : undefined;
  if (!seam) throw new TypeError("seamProblem(<port or field>, <value>): the first argument is a port or a field read from ctx.programs, such as ctx.programs.<part>.in.<port> or one of its fields");
  return valueProblem(seam.kind === "event" ? seam.of : seam, value);
}
