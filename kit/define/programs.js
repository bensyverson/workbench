// A Program as a value another Program holds (project/2026-11-29-stage-2-build-plan.md): how a builder chain is told
// from any other value, and `ctx.programs`, what a check may read of the Programs its own Program holds. A holder
// reads what the held Program's language declares (its ports as data, its frames, its params, its views) and never
// the held Program's record. Every read by a name that is not there is refused with the names there are (D037): a
// check that got `undefined` would take a branch silently.

import { describe } from "./tags.js";
import { isTool } from "./tool.js";
import { isHandle, isSide, handleText, handleInfo, viewsOf } from "./handles.js";
import { callSite } from "./site.js";
import { didYouMean } from "./codes.js";
import { printSeam, valueProblem } from "../seam/index.js";

/** @import * as T from "./define.js" */
/** @import { Seam } from "../seam/seam.js" */
/** @import { Loc } from "../parse/ast.js" */

/** The key a builder answers with its Program. */
export const PROGRAM = Symbol("program");

/**
 * What a held Program tells its holder: its opening name, its Dialect, the params it declares so far, and what
 * lowering it found of its frames (held.js).
 * @typedef {{ heldName(): string, g: { dialect: T.Dialect, lower: Function }, declared(): Map<string, unknown>, held: Map<string, { program: any }>, facts?: { record: Record<string, any>, extents: Record<string, { min: number[], max: number[] }>, edges: Array<{ from: string, to: string, edge: { scale: number[], offset: number[] } }>, declared: Record<string, unknown>, families: import("./define.js").LoweredFamilies } }} Held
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
  if (isTool(v)) return `a tool (${v.name}), which is no Program: a workbench file places its view in .show, ${v.name}.view.<view>`;
  if (isHandle(v)) return `${handleInfo(v).family ? "a port family" : "a handle"} (${handleText(v)})`;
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

/**
 * An input as data: a port, with whether it is required, a value input's default and an Event input's delivery.
 * @param {{ seam: Seam, seamText: string, note: string | null, required?: boolean, default?: unknown, delivery?: unknown }} p
 */
function inputOf(p) {
  return Object.assign(portOf(p), { required: p.required === true, ...(p.default !== undefined ? { default: p.default } : {}), ...(p.delivery !== undefined ? { delivery: p.delivery } : {}) });
}

/** @param {T.Dialect} dialect */
function declaredBy(dialect) {
  let d = DECLARED.get(dialect);
  if (!d) {
    const s = /** @type {any} */ (dialect.seams ?? { out: {}, in: {}, frames: {} });
    const side = (/** @type {Record<string, any>} */ ports, /** @type {(p: any) => object} */ as) => Object.fromEntries(Object.entries(ports).map(([n, p]) => [n, as(p)]));
    DECLARED.set(dialect, d = { out: side(s.out, portOf), in: side(s.in, inputOf), frame: Object.fromEntries(Object.entries(/** @type {Record<string, any>} */ (s.frames)).map(([n, f]) => [n, { dims: f.dims }])) });
  }
  return d;
}

/**
 * A held Program's outputs or inputs as a check reads them: its ports as data, each declared output with its value
 * for the Program as built, then its families, each member a port. A `to` member is the input it names, as an output.
 * @param {Held} p @param {"out" | "in"} side @param {Record<string, object>} ports  the Dialect's ports as data
 */
function sideData(p, side, ports) {
  const seams = /** @type {any} */ (p.g.dialect).seams;
  const facts = /** @type {NonNullable<Held["facts"]>} */ (p.facts);
  const out = { ...ports };
  if (side === "out") for (const [n, value] of Object.entries(facts.declared)) out[n] = Object.assign(portOf(seams.out[n]), { value });
  for (const [n, family] of Object.entries(/** @type {Record<string, any>} */ (seams?.families?.[side] ?? {}))) {
    const members = Object.fromEntries(Object.entries(facts.families[side][n]).map(([member, { to }]) => {
      if (!to) return [member, side === "out" ? portOf(family) : inputOf(family)];
      const target = /** @type {any} */ (p.held.get(to.part)).program.g.dialect.seams;
      const input = to.member !== undefined ? target.families.in[to.name] : target.in[to.name];
      return [member, Object.assign(portOf({ seam: input.seam, seamText: input.seamText, note: family.note }), { to: { ...to } })];
    }));
    out[n] = { family: family.family, of: family.of, note: family.note ?? "", members };
  }
  return out;
}

/** A refusal of a read by a name that is not there: thrown into the check, which stops. */
export class StrictRead extends Error {}

/** What a runtime probes unasked (a promise, JSON.stringify), beside symbols: answered with nothing, not refused. */
const QUIET = new Set(["then", "toJSON"]);

/** @param {unknown} v @returns {v is object}  a list or a plain object, which the view copies; a Date and the like stand as they are */
const isData = (v) => Array.isArray(v) || (v !== null && typeof v === "object" && (Object.getPrototypeOf(v) === Object.prototype || Object.getPrototypeOf(v) === null));

/**
 * A view of plain data in which a read by a name that is not there is refused: `report` records the refusal and gives
 * the error to throw. It is a proxy over a frozen copy that holds views in turn, so no descriptor or listing reaches
 * the data it was made from, and nothing takes a write. Listing (Object.keys), `in` and JSON.stringify are not reads
 * by name, and a list answers what every list has (`length`, `map`).
 * @param {any} source @param {string} path  how a message names it: `ctx.programs.<part>.in`
 * @param {(path: string, name: string, names: string[]) => Error} report
 * @param {Map<object, unknown>} [made]  the views made so far, so data met twice (or holding itself) is one view
 * @returns {any}
 */
function strict(source, path, report, made = new Map()) {
  if (!isData(source)) return source;
  const done = made.get(source);
  if (done) return done;
  const list = Array.isArray(source);
  /** @type {any} */
  const copy = list ? [] : {};
  const view = new Proxy(copy, {
    get(t, prop, receiver) {
      if (typeof prop === "symbol" || Object.hasOwn(t, prop) || (list && prop in t)) return Reflect.get(t, prop, receiver);
      if (QUIET.has(prop)) return undefined;
      throw report(path, prop, Object.keys(t));
    },
  });
  made.set(source, view);
  for (const k of Object.keys(source)) Object.defineProperty(copy, k, { value: strict(/** @type {any} */ (source)[k], `${path}.${k}`, report, made), enumerable: true, writable: true, configurable: true });
  Object.freeze(copy);
  const seam = SEAMS.get(source);
  if (seam) SEAMS.set(view, seam);
  return view;
}

/**
 * `ctx.programs` for one check: each held Program by its name, as `{ name, dialect, out, in, frame, edges, param, view }`.
 * @param {Held[]} held  the Programs this check may read
 * @param {(d: { code: string, message: string, tip: string, file: string, loc: Loc }) => void} push  takes the D037 of a read by a missing name
 */
export function programsView(held, push) {
  /** @type {Record<string, object>} */
  const parts = {};
  for (const p of held) {
    const d = declaredBy(p.g.dialect);
    const params = Object.fromEntries([...p.declared()].map(([n, decl]) => [n, decl !== null && typeof decl === "object" ? structuredClone(decl) : decl]));
    // every held Program a check reads was lowered first: a missing fact is the kit's bug, never an empty answer
    const facts = p.facts;
    if (!facts) throw new Error(`ctx.programs: '${p.heldName()}' was not lowered before a check read it`);
    const frame = Object.fromEntries(Object.entries(d.frame).map(([n, f]) => [n, Object.hasOwn(facts.extents, n) ? { ...f, extent: facts.extents[n] } : f]));
    const edges = facts.edges.map(({ from, to, edge }) => ({ from, to, ...edge }));
    Object.defineProperty(parts, p.heldName(), { value: { name: p.heldName(), dialect: p.g.dialect.name, out: sideData(p, "out", d.out), in: sideData(p, "in", d.in), frame, edges, param: params, view: Object.fromEntries(Object.entries(viewsOf(p.g.lower) ?? {}).map(([n, v]) => [n, { ...v }])) }, enumerable: true, writable: true, configurable: true });
  }
  return strict(parts, "ctx.programs", (path, name, names) => {
    const at = callSite();
    // text and arithmetic ask for these: say so, since the check wrote neither name
    const asValue = name === "toString" || name === "valueOf" ? " It is not a value: it cannot be written into text or compared as a number." : "";
    const message = `a check reads ${path}.${name}, and ${path} has no '${name}'.${didYouMean(name, names)} ${names.length ? `It has: ${names.join(", ")}` : "It has nothing"}.${asValue}`;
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
