// defineGrammar's checks: every problem in a Grammar definition, collected (D001, D009–D011, D014, D015, D036).

import { holderOnly } from "./validate-oneof.js";
import { checkFamilies } from "./validate-families.js";
import { didYouMean, an } from "./codes.js";
import { checkKeys, listed } from "./types.js";
import { TAG, isPlainObject, kindOf, describe, tagged } from "./tags.js";
import { openKey } from "./record.js";
import { eachTag, cannotStop, nestsPast } from "./validate-shapes.js";
import { DEPTH_CEILING, NESTING_CEILING } from "./shapes.js";

/** @import { Problem } from "./types.js" */
/** @import * as T from "./define.js" */

/**
 * What a spec's check reads of the Grammar around it: the Dialect's slot conventions, the Grammar's shape names, and
 * the shape objects the check is inside (one met again holds itself, D036).
 * @typedef {{ conventions: string[], names: string[], inside: Set<object> }} Cx
 */

const GRAMMAR_KEYS = Object.freeze(["root", "constructs"]);
const GRAMMAR_OPTIONAL = Object.freeze(["params", "shapes"]);
const IDENT = /^[A-Za-z_$][\w$]*$/;
const CONSTRUCT_KEYS = Object.freeze(["opens", "parent", "required", "slots", "record", "state", "names", "rejected", "check"]);
const SLOT_KEYS = Object.freeze(["kind", "args", "unit", "once", "required", "as", "check"]);
const SLOT_KINDS = Object.freeze(["decl", "unit"]);
export const SHAPE_NAMES = Object.freeze(["number", "string", "boolean", "string[]", "number[]"]);
/** Properties a runtime or test library probes on any object; the builder answers them with undefined, so no slot or construct may take one. */
export const PROBES = Object.freeze(["then", "toJSON", "constructor", "inspect", "asymmetricMatch", "nodeType", "$$typeof", "valueOf", "toString", "prototype"]);
/**
 * The probes that are Object.prototype's own members. A param may take one of these names, since a lambda reads
 * it like any other (`u.constructor`), and the run's `$` answers a declared one by name; any other probe is B004
 * as a param's name.
 */
export const OBJECT_PROBES = Object.freeze(["constructor", "valueOf", "toString"]);
/** The bounds a number shape takes in data("number", { … }). */
const BOUNDS = Object.freeze(["min", "above", "max", "below", "whole"]);
/** The keys a spec's trailing options object may hold, by spec; any other spec takes only `as`. */
const SPEC_OPTIONS = /** @type {Record<string, string[]>} */ ({ name: ["as", "within"], data: ["as", ...BOUNDS], ref: ["as", "kind", "use", "tip"], rest: ["as", "min"] });
/** The namespace the kit fills from a Dialect's ports.in, which ref("in") names. */
export const INPUTS_NS = "in";
/** What `ref(ns, { use })` may say: each declared name of the namespace is used exactly once through such a ref, or at most once. */
export const REF_USES = Object.freeze(["once", "atMostOnce"]);

/**
 * The fix line a Grammar gives a namespace's B019 in its own words: the `tip` of the first ref of it that says
 * `use: "once"` with one (a B018 takes the tip of the ref the second use was written through).
 * @param {Record<string, any>} cs @param {Record<string, unknown>} shapes
 * @returns {Map<string, string>}
 */
export function useTips(cs, shapes) {
  /** @type {Map<string, string>} */
  const out = new Map();
  for (const c of Object.values(cs)) {
    for (const specs of [c.opens, ...Object.values(isPlainObject(c.slots) ? c.slots : {}).map((s) => /** @type {any} */ (s)?.args)]) refsIn(specs, shapes, (r) => {
      const o = isPlainObject(r.opts) ? r.opts : {};
      if (typeof r.ns === "string" && o.use === "once" && typeof o.tip === "string" && !out.has(r.ns)) out.set(r.ns, o.tip);
    });
  }
  return out;
}

/**
 * The namespaces some ref of the Grammar counts the uses of, each "once" when any ref of it says so (then a name
 * never used is refused too), else "atMostOnce".
 * @param {Record<string, any>} cs @param {Record<string, unknown>} shapes
 * @returns {Map<string, string>}
 */
export function usedNamespaces(cs, shapes) {
  /** @type {Map<string, string>} */
  const out = new Map();
  for (const c of Object.values(cs)) {
    for (const specs of [c.opens, ...Object.values(isPlainObject(c.slots) ? c.slots : {}).map((s) => /** @type {any} */ (s)?.args)]) refsIn(specs, shapes, (r) => {
      const use = isPlainObject(r.opts) ? r.opts.use : undefined;
      if (typeof r.ns === "string" && typeof use === "string" && out.get(r.ns) !== "once") out.set(r.ns, use);
    });
  }
  return out;
}

/** What `ref("in", { kind })` may ask for: only Event inputs, or only value inputs. */
export const INPUT_KINDS = Object.freeze(["event", "value"]);
/** The handles every builder has: a slot or child construct of one of these names could never be called. */
export const HANDLE_SIDES = Object.freeze(["out", "in", "frame"]);
/** Methods every builder has, which no slot or construct may take. */
export const KIT_METHODS = Object.freeze(["check", "build"]);

/**
 * A construct's ancestors, nearest first; stops at a cycle or an unknown parent.
 * @param {Record<string, any>} cs @param {string} name
 */
export function ancestors(cs, name) {
  /** @type {string[]} */
  const out = [];
  let p = cs[name]?.parent;
  while (typeof p === "string" && cs[p] && p !== name && !out.includes(p)) { out.push(p); p = cs[p].parent; }
  return out;
}

/**
 * A construct's own methods: its slots and the child constructs opened from it.
 * @param {Record<string, any>} cs @param {string} name
 */
export function ownMethods(cs, name) {
  const slots = isPlainObject(cs[name]?.slots) ? Object.keys(cs[name].slots) : [];
  return [...slots, ...Object.entries(cs).filter(([, c]) => c.parent === name).map(([n]) => n)];
}

/**
 * What an opt() or rest() holds: its one spec. @param {unknown} spec @returns {unknown}
 */
const heldBy = (spec) => { const t = /** @type {any} */ (tagged(spec)); return t?.[TAG] === "opt" ? t.of : t?.[TAG] === "rest" ? t.spec : undefined; };

/**
 * Whether an opt() or rest() holds itself, directly or through others: no argument could be read through it.
 * @param {unknown} spec
 */
function holdsItself(spec) {
  const seen = new Set();
  for (let s = spec; kindOf(s) === "opt" || kindOf(s) === "rest"; s = heldBy(s)) { if (seen.has(s)) return true; seen.add(s); }
  return false;
}

/**
 * Every namespace a spec list declares into with name(ns), through opt() and rest() (one that holds itself, which is
 * D036, declares nothing).
 * @param {unknown[]} specs @param {string} construct
 * @param {Set<string>} into
 */
function declared(specs, construct, into) {
  for (const spec of specs) {
    const seen = new Set();
    let s = spec;
    for (; (kindOf(s) === "opt" || kindOf(s) === "rest") && !seen.has(s); s = heldBy(s)) seen.add(s);
    const t = tagged(s);
    if (t?.[TAG] === "name") into.add(typeof t.ns === "string" ? t.ns : construct);
    if (t?.[TAG] === "program" && typeof t.ns === "string") into.add(t.ns);
  }
}

/** The sides a handle() argument may take: the handles every builder has. */
export const HANDLE_ARG_SIDES = Object.freeze(["out", "in", "frame", "param", "view"]);

/**
 * The namespaces a Grammar's program() specs declare into: the ones whose names are Programs it holds. A ref() of
 * one takes the Program by value, and a handle()'s `of` names one.
 * @param {Record<string, any>} cs
 * @returns {Set<string>}
 */
export function heldNamespaces(cs) {
  /** @type {Set<string>} */
  const out = new Set();
  for (const c of Object.values(cs)) for (const s of Object.values(isPlainObject(c?.slots) ? c.slots : {})) {
    for (const spec of Array.isArray(/** @type {any} */ (s)?.args) ? /** @type {any} */ (s).args : []) { const t = tagged(spec); if (t?.[TAG] === "program" && typeof t.ns === "string") out.add(t.ns); }
  }
  return out;
}

/**
 * program() and handle() against the Grammar around them (D011): a program() is the first argument of a decl slot of
 * a construct whose record is by slot, in a namespace no name() declares into; a handle()'s `of` names a namespace
 * some program() declares.
 * @param {Record<string, any>} cs @param {Record<string, unknown>} shapes @param {Problem[]} out
 */
function checkHeld(cs, shapes, out) {
  const held = heldNamespaces(cs);
  const named = new Set(nameSpecs(cs).map((n) => n.ns));
  /** @type {Set<object>} */
  const seen = new Set();
  const ofs = (/** @type {unknown} */ specs, /** @type {Array<string | number>} */ path) => eachTag(specs, shapes, (t) => {
    const of = t[TAG] === "handle" && isPlainObject(t.opts) ? t.opts.of : undefined;
    if (typeof of !== "string" || held.has(of) || seen.has(t)) return;
    seen.add(t);
    out.push({ code: "D011", path, message: `handle(…, { of: "${of}" }): no program("${of}") of this Grammar declares ${an(of)}, so no Program is held there to name a member of.${didYouMean(of, [...held])}`, tip: held.size ? `of: one of ${listed([...held])}` : `take the Program first, with a slot: args: [program("${of}")]` });
  });
  for (const [cn, c] of Object.entries(cs)) {
    const path = ["constructs", cn];
    if (Array.isArray(c.opens)) c.opens.forEach((/** @type {unknown} */ spec, /** @type {number} */ i) => {
      if (kindOf(spec) === "program") out.push({ code: "D011", path: [...path, "opens", i], message: `construct '${cn}', opens, argument ${i + 1}: program() in an opening is not built; a Program is taken by a decl slot, whose record key holds it by name.`, tip: `put it in a decl slot of '${cn}' or its parent: args: [program("${String(/** @type {any} */ (spec).ns)}")]` });
    });
    ofs(c.opens, [...path, "opens"]);
    for (const [sn, s] of Object.entries(isPlainObject(c.slots) ? c.slots : {})) {
      const args = /** @type {any} */ (s)?.args;
      if (!Array.isArray(args)) continue;
      args.forEach((/** @type {unknown} */ spec, /** @type {number} */ i) => {
        if (kindOf(spec) !== "program") return;
        if (i !== 0) out.push({ code: "D011", path: [...path, "slots", sn, "args"], message: `slot '${cn}.${sn}', args, argument ${i + 1}: program() is the first argument of its slot, since the record keys the slot by the Program's name.`, tip: `move it first, or take a Program already held with ref("${String(/** @type {any} */ (spec).ns)}")` });
        else if (c.record === "calls") out.push({ code: "D011", path: [...path, "slots", sn, "args"], message: `slot '${cn}.${sn}': program() on a construct with record: "calls" is not built; a record of calls has no key to hold the Program's Dialect under.`, tip: `take the Program in a slot of a construct whose record is by slot, and name it here with ref("${String(/** @type {any} */ (spec).ns)}")` });
      });
      ofs(args, [...path, "slots", sn, "args"]);
    }
  }
  for (const [n, entry] of Object.entries(shapes)) ofs(entry, ["shapes", n]);
  const oneOfs = (/** @type {unknown} */ specs, /** @type {Array<string | number>} */ path) => eachTag(specs, shapes, (t) => {
    const apart = t[TAG] === "oneOf" && !seen.has(t) ? holderOnly(/** @type {any} */ (t).of, shapes, held) : null;
    if (!apart) return;
    seen.add(t);
    out.push({ code: "D011", path, message: `oneOf(): two of its forms differ only in which Programs they name a thing of ('${apart[0]}' or '${apart[1]}'), and the first form a value fits is taken at the call, before it is known where its Program is held, so the second could never be.`, tip: "take each in a slot of its own, or tell the forms apart by a key, a side or a kind" });
  });
  for (const [cn, c] of Object.entries(cs)) {
    oneOfs(c.opens, ["constructs", cn, "opens"]);
    for (const [sn, s] of Object.entries(isPlainObject(c.slots) ? c.slots : {})) oneOfs(/** @type {any} */ (s)?.args, ["constructs", cn, "slots", sn, "args"]);
  }
  for (const [n, entry] of Object.entries(shapes)) oneOfs(entry, ["shapes", n]);
  for (const ns of held) {
    if (named.has(ns)) out.push({ code: "D011", path: ["constructs"], message: `the namespace '${ns}' is declared into by both name() and program(): a ref("${ns}") could not tell whether it takes a name as text or a Program by value.`, tip: "use two namespaces" });
    if (ns === INPUTS_NS) out.push({ code: "D011", path: ["constructs"], message: 'a program("in") declares into the namespace the kit fills from the Dialect\'s ports.in.', tip: "use another namespace" });
  }
}

/**
 * A handle() spec (D011): one side or a list of them, then { of, kind? }.
 * @param {T.HandleTag} s @param {(m: string, tip: string) => void} bad
 */
function checkHandle(s, bad) {
  const tip = 'handle("out", { of: "<ns>" }), or handle(["in", "param"], { of: "<ns>" })';
  const sides = Array.isArray(s.sides) ? s.sides : [s.sides];
  const o = /** @type {Record<string, unknown>} */ (isPlainObject(s.opts) ? s.opts : {});
  if (s.count !== 1 || !sides.length || !sides.every((x, i) => HANDLE_ARG_SIDES.includes(/** @type {string} */ (x)) && sides.indexOf(x) === i)) bad(`handle() takes one side or a list of sides, each one of ${HANDLE_ARG_SIDES.map((x) => `"${x}"`).join(", ")} and named once, not ${Array.isArray(s.sides) ? `[${s.sides.map(describe).join(", ")}]` : describe(s.sides)}.`, tip);
  else if (!isPlainObject(s.opts) || !Object.keys(o).every((k) => k === "of" || k === "kind" || k === "family") || typeof o.of !== "string" || o.of === "") bad("handle()'s last argument is { of, kind, family }: of (required) is the namespace a program() of this Grammar declares, kind (optional) asks for an Event or a value port, family (optional) for a whole port family.", tip);
  else if (o.family !== undefined && o.family !== true) bad(`handle(…, { family }): family is true or left out, not ${describe(o.family)}.`, 'handle("out", { of: "<ns>", family: true })');
  else if (o.family === true && !sides.every((x) => x === "out" || x === "in")) bad(`handle(…, { family }): only an out or an in has families, and this takes ${sides.map((x) => `"${x}"`).join(" or ")}.`, 'handle("out", { of: "<ns>", family: true })');
  else if (o.kind !== undefined && !INPUT_KINDS.includes(/** @type {string} */ (o.kind))) bad(`handle(…, { kind }): kind is "event" or "value", not ${describe(o.kind)}.`, 'handle("in", { of: "<ns>", kind: "event" })');
  else if (o.kind !== undefined && !sides.every((x) => x === "out" || x === "in")) bad(`handle(…, { kind }): kind narrows an out or an in, and this takes ${sides.map((x) => `"${x}"`).join(" or ")}; a frame, a param and a view have no kind.`, "remove kind, or take only out or in here");
}

/**
 * A program() spec (D011): one namespace, then { dialect? }. Where it may stand is checkHeld's.
 * @param {T.ProgramTag} s @param {(m: string, tip: string) => void} bad
 */
function checkProgram(s, bad) {
  const o = /** @type {Record<string, unknown>} */ (isPlainObject(s.opts) ? s.opts : {});
  if (s.count !== 1 || typeof s.ns !== "string" || !IDENT.test(s.ns)) bad("program() takes the namespace its Programs' names are declared in, as one string.", 'program("<ns>")');
  else if (s.opts !== undefined && (!isPlainObject(s.opts) || !Object.keys(o).every((k) => k === "dialect") || typeof o.dialect !== "string" || o.dialect === "")) bad("program()'s last argument may only be { dialect }: the name of the one Dialect whose Programs it takes, a string.", `program("${s.ns}", { dialect: "<Dialect name>" })`);
}

/**
 * Every name() a construct declares with, at the top of its opens and slots' args: the spec, its namespace,
 * and where it sits.
 * @param {Record<string, any>} cs
 * @returns {Array<{ cn: string, spec: T.NameTag, ns: string, path: Array<string | number> }>}
 */
function nameSpecs(cs) {
  /** @type {Array<{ cn: string, spec: T.NameTag, ns: string, path: Array<string | number> }>} */
  const out = [];
  for (const [cn, c] of Object.entries(cs)) {
    const lists = [[["constructs", cn, "opens"], c.opens], ...Object.entries(isPlainObject(c.slots) ? c.slots : {}).map(([sn, s]) => [["constructs", cn, "slots", sn, "args"], /** @type {any} */ (s)?.args])];
    for (const [path, specs] of lists) {
      if (!Array.isArray(specs)) continue;
      specs.forEach((s, i) => { const t = tagged(s); if (t?.[TAG] === "name") out.push({ cn, spec: /** @type {T.NameTag} */ (t), ns: typeof t.ns === "string" ? t.ns : cn, path: [...path, i] }); });
    }
  }
  return out;
}

/**
 * Each namespace a `name(ns, { within })` scopes, to the construct it is unique within (a namespace without
 * `within` spans the whole Program and is not listed). The builder resolves names and refs by it.
 * @param {Record<string, any>} cs
 * @returns {Map<string, string>}
 */
export function scopedNamespaces(cs) {
  /** @type {Map<string, string>} */
  const out = new Map();
  for (const { spec, ns } of nameSpecs(cs)) if (typeof spec.within === "string" && !out.has(ns)) out.set(ns, spec.within);
  return out;
}

/**
 * Every ref() a spec list holds, at any depth (through opt, rest, data shapes and shape names; validate-shapes.js's
 * eachTag), with its options.
 * @param {unknown} spec @param {Record<string, unknown>} shapes @param {(ref: { ns: unknown, opts: unknown }) => void} found
 */
function refsIn(spec, shapes, found) {
  eachTag(spec, shapes, (t) => { if (t[TAG] === "ref") found({ ns: t.ns, opts: t.opts }); });
}

/**
 * The Grammar against its Dialect's seams (D031): a ref("in") names one of ports.in, so the Dialect must declare
 * some; the kit fills the in namespace, so no name("in"); every builder has .out, .in and .frame, so no slot or
 * child construct takes one of those names; a ref's kind asks for Event or value inputs, so only on ref("in").
 * @param {T.Dialect | null} dialect @param {Record<string, any>} cs @param {Record<string, unknown>} shapes @param {Set<string>} programNs @param {Problem[]} out
 */
function checkSeams(dialect, cs, shapes, programNs, out) {
  const inputs = dialect ? Object.keys(dialect.seams?.in ?? {}) : [];
  let noInputs = false;
  for (const [cn, c] of Object.entries(cs)) {
    const lists = [[["constructs", cn, "opens"], c.opens], ...Object.entries(isPlainObject(c.slots) ? c.slots : {}).map(([sn, s]) => [["constructs", cn, "slots", sn, "args"], /** @type {any} */ (s)?.args])];
    for (const [path, specs] of lists) refsIn(specs, shapes, (r) => {
      const kind = isPlainObject(r.opts) ? r.opts.kind : undefined;
      if (r.ns === INPUTS_NS && !inputs.length && dialect && !noInputs) {
        noInputs = true;
        out.push({ code: "D031", path: /** @type {Array<string | number>} */ (path), message: `a ref("in") names one of the Dialect's inputs, and the ${dialect.name} Dialect declares no ports.in.`, tip: 'declare the input in defineDialect: ports: { in: { burst: { seam: "Event<{ … }>", note: "…" } } }' });
      }
      // a use is counted against the names the Program declares, so only a namespace some name() declares has one
      const use = isPlainObject(r.opts) ? r.opts.use : undefined;
      if (use !== undefined && !REF_USES.includes(/** @type {string} */ (use))) out.push({ code: "D011", path: /** @type {Array<string | number>} */ (path), message: `ref("${String(r.ns)}", { use }): use is "once" or "atMostOnce", not ${describe(use)}.`, tip: `ref("${String(r.ns)}", { use: "once" })` });
      else if (use !== undefined && !programNs.has(/** @type {string} */ (r.ns))) out.push({ code: "D011", path: /** @type {Array<string | number>} */ (path), message: `ref("${String(r.ns)}", { use }): no name("${String(r.ns)}") of this Grammar declares ${an(String(r.ns))}, so the kit cannot count its uses.`, tip: `remove use, or declare the names with a slot: args: [name("${String(r.ns)}"), …]` });
      const tip = isPlainObject(r.opts) ? r.opts.tip : undefined;
      if (tip !== undefined && !(typeof tip === "string" && tip.trim() !== "")) out.push({ code: "D011", path: /** @type {Array<string | number>} */ (path), message: `ref("${String(r.ns)}", { tip }): tip is the fix line as a string, not ${describe(tip)}.`, tip: `ref("${String(r.ns)}", { use: "once", tip: "<what to do about a name used twice or never>" })` });
      else if (tip !== undefined && use === undefined) out.push({ code: "D011", path: /** @type {Array<string | number>} */ (path), message: `ref("${String(r.ns)}", { tip }): tip is said with a B018 or B019, so it goes beside use.`, tip: `ref("${String(r.ns)}", { use: "once", tip: "<…>" }), or remove tip` });
      if (kind === undefined) return;
      if (r.ns !== INPUTS_NS) out.push({ code: "D031", path: /** @type {Array<string | number>} */ (path), message: `ref("${String(r.ns)}", { kind }): only ref("in") takes a kind, which asks for Event or value inputs.`, tip: `remove kind, or write ref("in", { kind: "event" })` });
      else if (!INPUT_KINDS.includes(/** @type {string} */ (kind))) out.push({ code: "D031", path: /** @type {Array<string | number>} */ (path), message: `ref("in", { kind }): kind is "event" or "value", not ${describe(kind)}.`, tip: 'ref("in", { kind: "event" })' });
    });
    if (c.parent !== undefined && HANDLE_SIDES.includes(cn)) out.push({ code: "D031", path: ["constructs", cn], message: `the child construct '${cn}' would be a method named like the handles every builder has (.out, .in, .frame).`, tip: `rename '${cn}'` });
    for (const sn of Object.keys(isPlainObject(c.slots) ? c.slots : {})) if (HANDLE_SIDES.includes(sn)) out.push({ code: "D031", path: ["constructs", cn, "slots", sn], message: `construct '${cn}': the slot '${sn}' is named like the handles every builder has (.out, .in, .frame).`, tip: `rename '${sn}'` });
  }
  if (programNs.has(INPUTS_NS)) out.push({ code: "D031", path: ["constructs"], message: 'a name("in") declares into the namespace the kit fills from the Dialect\'s ports.in.', tip: "use another namespace" });
}

/**
 * name()'s `within`: a construct that is the declaring one or an ancestor of it, one scope per namespace, and
 * every ref into a scoped namespace inside an instance of its `within` construct (D011).
 * @param {Record<string, any>} cs @param {Record<string, unknown>} shapes @param {Problem[]} out
 */
function checkWithin(cs, shapes, out) {
  const names = Object.keys(cs);
  /** @type {Map<string, { within: unknown, cn: string }>} */
  const first = new Map();
  for (const { cn, spec, ns, path } of nameSpecs(cs)) {
    const w = spec.within;
    const enclosing = [cn, ...ancestors(cs, cn)];
    if (w !== undefined) {
      if (typeof w !== "string") out.push({ code: "D011", path, message: `construct '${cn}': name("${ns}")'s within must be the name of a construct, not ${describe(w)}.`, tip: `name("${ns}", { within: "${cn}" })` });
      else if (!cs[w]) out.push({ code: "D011", path, message: `construct '${cn}': name("${ns}")'s within '${w}' names no construct.${didYouMean(w, names)}`, tip: `within: one of ${listed(enclosing)}` });
      else if (w === cn && path[2] === "opens") out.push({ code: "D011", path, message: `construct '${cn}': name("${ns}") opens '${cn}', so it is its own instance's name and no instance of '${cn}' encloses it; within '${cn}' would never check it for duplicates.`, tip: `within: an ancestor of '${cn}', or remove within` });
      else if (!enclosing.includes(w)) out.push({ code: "D011", path, message: `construct '${cn}': name("${ns}")'s within '${w}' is not '${cn}' or one of its ancestors, so no '${w}' instance encloses the name.`, tip: `within: one of ${listed(enclosing)}` });
    }
    const seen = first.get(ns);
    if (!seen) first.set(ns, { within: w, cn });
    else if (seen.within !== w) out.push({ code: "D011", path, message: `construct '${cn}': the namespace '${ns}' is declared ${w === undefined ? "Program-wide" : `within '${String(w)}'`} here and ${seen.within === undefined ? "Program-wide" : `within '${String(seen.within)}'`} in '${seen.cn}'; a namespace has one scope.`, tip: `give every name("${ns}") the same within, or use two namespaces` });
  }
  const scoped = scopedNamespaces(cs);
  for (const [cn, c] of Object.entries(cs)) {
    const enclosing = [cn, ...ancestors(cs, cn)];
    const where = [[["constructs", cn, "opens"], c.opens], ...Object.entries(isPlainObject(c.slots) ? c.slots : {}).map(([sn, s]) => [["constructs", cn, "slots", sn, "args"], /** @type {any} */ (s)?.args])];
    for (const [path, specs] of where) refsIn(specs, shapes, ({ ns }) => {
      const w = typeof ns === "string" ? scoped.get(ns) : undefined;
      if (typeof ns === "string" && w !== undefined && cs[w] && !enclosing.includes(w)) out.push({ code: "D011", path, message: `construct '${cn}': ref("${ns}") stands outside every ${w}, but ${an(ns)} is unique only within one ${w} (name("${ns}", { within: "${w}" })), so it would name no ${ns}.`, tip: `move the ref into '${w}' or a construct under it, or declare name("${ns}") without within` });
    });
  }
}

/**
 * D011 for each shapes entry and argument spec that nests more than NESTING_CEILING shapes inline: a shape further in
 * could match nothing, and the walks over a spec would overflow the stack.
 * @param {Record<string, any>} cs @param {Record<string, unknown>} shapes
 * @returns {Problem[]}
 */
function tooDeepInline(cs, shapes) {
  /** @type {Array<[Array<string | number>, string, unknown]>} */
  const specs = Object.entries(shapes).map(([n, entry]) => [["shapes", n], `shape '${n}'`, entry]);
  for (const [cn, c] of Object.entries(cs)) {
    if (Array.isArray(c.opens)) c.opens.forEach((/** @type {unknown} */ spec, /** @type {number} */ i) => specs.push([["constructs", cn, "opens"], `construct '${cn}', opens, argument ${i + 1}`, spec]));
    for (const [sn, s] of Object.entries(isPlainObject(c.slots) ? c.slots : {})) {
      const args = /** @type {any} */ (s)?.args;
      if (Array.isArray(args)) args.forEach((spec, i) => specs.push([["constructs", cn, "slots", sn, "args"], `slot '${cn}.${sn}', args, argument ${i + 1}`, spec]));
    }
  }
  return specs.filter(([, , spec]) => nestsPast(spec, NESTING_CEILING)).map(([path, where]) => ({ code: "D011", path, message: `${where}: this shape nests more than ${NESTING_CEILING} shapes inline, and a value nests at most ${NESTING_CEILING}.`, tip: 'name a part of it in shapes, or flatten it: shapes: { <node>: … }, then listOf("<node>")' }));
}

/**
 * @param {T.Dialect | null} dialect @param {unknown} def
 * @returns {Problem[]}
 */
export function validateGrammar(dialect, def) {
  /** @type {Problem[]} */
  const out = [];
  if (!dialect) out.push({ code: "D011", path: [], message: "defineGrammar's first argument is not a Dialect: pass what defineDialect returned.", tip: "defineGrammar(myDialect, { … })" });
  if (!isPlainObject(def)) return [...out, { code: "D011", path: [], message: `defineGrammar's second argument must be { root, constructs }, not ${describe(def)}.`, tip: `defineGrammar(d, { root: "program", constructs: { program: { … } } })` }];
  checkKeys(def, [...GRAMMAR_KEYS, ...GRAMMAR_OPTIONAL], GRAMMAR_KEYS, [], "defineGrammar", out);
  const raw = isPlainObject(def.constructs) ? def.constructs : {};
  if (def.constructs !== undefined && !isPlainObject(def.constructs)) out.push({ code: "D011", path: ["constructs"], message: "constructs must be an object of named constructs.", tip: "constructs: { program: { opens: [name()], slots: { … } } }" });
  /** @type {Record<string, any>} */
  const cs = Object.fromEntries(Object.entries(raw).filter(([, c]) => isPlainObject(c)));
  const names = Object.keys(cs);
  /** @type {Record<string, unknown>} */
  const shapes = isPlainObject(def.shapes) ? def.shapes : {};
  // first, and alone: every check below walks a spec by calling itself
  const deep = tooDeepInline(cs, shapes);
  if (deep.length) return [...out, ...deep];
  /** @type {Cx} */
  const cx = { conventions: dialect ? Object.keys(dialect.def.slots ?? {}) : [], names: Object.keys(shapes), inside: new Set() };
  checkShapes(def.shapes, shapes, cx, out);

  if ("root" in def) {
    if (typeof def.root !== "string" || !cs[def.root]) out.push({ code: "D010", path: ["root"], message: `root ${describe(def.root)} is not a construct.${typeof def.root === "string" ? didYouMean(def.root, names) : ""}`, tip: `root: one of ${listed(names)}` });
    else if (cs[def.root].parent !== undefined) out.push({ code: "D010", path: ["constructs", def.root, "parent"], message: `the root construct '${def.root}' has a parent; the root is the Program itself.`, tip: `remove parent from '${def.root}'` });
  }

  /** Program namespaces: what name(ns) declares anywhere. */
  const programNs = new Set();
  for (const [cn, c] of Object.entries(cs)) {
    if (Array.isArray(c.opens)) declared(c.opens, cn, programNs);
    for (const s of Object.values(isPlainObject(c.slots) ? c.slots : {})) if (Array.isArray(/** @type {any} */ (s)?.args)) declared(/** @type {any} */ (s).args, cn, programNs);
  }

  for (const [cn, c] of Object.entries(raw)) {
    const path = ["constructs", cn];
    if (!isPlainObject(c)) { out.push({ code: "D011", path, message: `construct '${cn}' must be an object with opens and slots.`, tip: `${cn}: { opens: [name()], slots: { … } }` }); continue; }
    checkKeys(c, CONSTRUCT_KEYS, [], path, `construct '${cn}'`, out);
    if (KIT_METHODS.includes(cn)) out.push({ code: "D010", path, message: `construct '${cn}' takes the name of a method every builder has.`, tip: `rename it; ${listed([...KIT_METHODS])} are the kit's` });
    if (c.parent !== undefined) {
      if (typeof c.parent !== "string" || !cs[c.parent] || c.parent === cn) out.push({ code: "D010", path: [...path, "parent"], message: `construct '${cn}' has parent ${describe(c.parent)}, which is not ${c.parent === cn ? "another" : "a"} construct.${typeof c.parent === "string" ? didYouMean(c.parent, names.filter((n) => n !== cn)) : ""}`, tip: `parent: one of ${listed(names.filter((n) => n !== cn))}` });
      else if (typeof def.root === "string" && !ancestors(cs, cn).includes(def.root)) out.push({ code: "D010", path: [...path, "parent"], message: `construct '${cn}' does not reach the root through parent.`, tip: "make the parents form a tree under the root" });
    }
    if (PROBES.includes(cn)) out.push({ code: "D018", path, message: `construct '${cn}' takes a name that runtimes and test libraries probe on every object (${listed([...PROBES])}); its method could never be called.`, tip: `rename '${cn}'` });
    if (c.opens !== undefined) {
      checkSpecs(c.opens, cx, [...path, "opens"], `construct '${cn}', opens`, out);
      if (Array.isArray(c.opens)) c.opens.forEach((/** @type {unknown} */ spec, /** @type {number} */ i) => {
        if (holdsLambda(spec, shapes)) out.push({ code: "D019", path: [...path, "opens", i], message: `construct '${cn}', opens, argument ${i + 1}: a lambda in an opening is not built yet; only a slot's lambdas are lowered.`, tip: `put the lambda in a decl slot of '${cn}'` });
        // the record keeps one value per opening key, so a rest tail there would keep only its first value
        else if (tagged(spec)?.[TAG] === "rest") out.push({ code: "D019", path: [...path, "opens", i], message: `construct '${cn}', opens, argument ${i + 1}: rest() in an opening is not built yet; an opening argument is one value under one record key.`, tip: `put the values in a decl slot of '${cn}' that takes rest(…)` });
      });
    }
    if (c.required !== undefined) {
      if (typeof c.required !== "boolean") out.push({ code: "D011", path: [...path, "required"], message: `construct '${cn}': required must be true or false, not ${describe(c.required)}.`, tip: "required: true" });
      else if (c.parent === undefined) out.push({ code: "D011", path: [...path, "required"], message: `construct '${cn}' has no parent, so required means nothing on it: the root is the Program itself, and only a child construct can be required of its parent.`, tip: `remove required from '${cn}'` });
    }
    if (c.record !== undefined && c.record !== "calls") out.push({ code: "D011", path: [...path, "record"], message: `construct '${cn}': record must be "calls", not ${describe(c.record)}.`, tip: `record: "calls", or remove it` });
    if (c.check !== undefined && typeof c.check !== "function") out.push({ code: "D011", path: [...path, "check"], message: `construct '${cn}': check must be a function (record, ctx) => ….`, tip: "check(record, ctx) { … }" });
    if (c.state !== undefined) {
      const st = c.state;
      if (c.record !== "calls") out.push({ code: "D015", path: [...path, "state"], message: `construct '${cn}' has a state but no record: "calls"; state is threaded through calls in order.`, tip: `add record: "calls" to '${cn}'` });
      if (!isPlainObject(st)) out.push({ code: "D015", path: [...path, "state"], message: `construct '${cn}': state must be { init, step, names }.`, tip: "state: { init(opened, ctx) { … }, step(state, call, inferred, ctx) { … } }" });
      else {
        checkKeys(st, ["init", "step", "names"], [], [...path, "state"], `construct '${cn}''s state`, out);
        for (const k of ["init", "step"]) if (typeof st[k] !== "function") out.push({ code: "D015", path: [...path, "state", k], message: `construct '${cn}''s state has no ${k} function.`, tip: k === "init" ? "init(opened, { program, stateOf }) { return { … }; }" : "step(state, call, inferred, { program, stateOf, error }) { return state; }" });
        if (st.names !== undefined && !(isPlainObject(st.names) && Object.values(st.names).every((f) => typeof f === "function"))) out.push({ code: "D015", path: [...path, "state", "names"], message: `construct '${cn}': state.names must map each namespace to a function of the state.`, tip: "names: { column: (state) => Object.keys(state.columns) }" });
        for (const ns of Object.keys(isPlainObject(st.names) ? st.names : {})) if (programNs.has(ns)) out.push({ code: "D015", path: [...path, "state", "names", ns], message: `construct '${cn}''s state namespace '${ns}' is also a Program namespace (a name("${ns}") declares into it).`, tip: `rename the state namespace or the name() namespace` });
      }
    }
    if (c.names !== undefined) {
      if (c.state !== undefined) out.push({ code: "D015", path: [...path, "names"], message: `construct '${cn}' has both state and names; a construct with state declares its namespaces in state.names.`, tip: `move them to state.names, as (state) => […]` });
      else if (!(isPlainObject(c.names) && Object.values(c.names).every((f) => typeof f === "function"))) out.push({ code: "D015", path: [...path, "names"], message: `construct '${cn}': names must map each namespace to a function (record, { program, stateOf }) => names.`, tip: "names: { column: (record, { stateOf }) => Object.keys(stateOf(record.table).columns) }" });
      for (const ns of Object.keys(isPlainObject(c.names) ? c.names : {})) if (programNs.has(ns)) out.push({ code: "D015", path: [...path, "names", ns], message: `construct '${cn}''s namespace '${ns}' is also a Program namespace (a name("${ns}") declares into it).`, tip: `rename one of the two namespaces` });
    }
    if (c.rejected !== undefined) {
      if (!isPlainObject(c.rejected)) out.push({ code: "D011", path: [...path, "rejected"], message: `construct '${cn}': rejected must be an object of { message, tip, fix }.`, tip: `rejected: { sql: { message: "…", tip: "…" } }` });
      else for (const [rn, r] of Object.entries(c.rejected)) {
        if (!isPlainObject(r) || typeof r.message !== "string") { out.push({ code: "D011", path: [...path, "rejected", rn], message: `rejected '${rn}' must be { message, tip, fix }.`, tip: `${rn}: { message: "…", tip: "…" }` }); continue; }
        checkKeys(r, ["message", "tip", "fix"], ["message"], [...path, "rejected", rn], `rejected '${rn}'`, out);
        for (const k of ["tip", "fix"]) if (r[k] !== undefined && typeof r[k] !== "string") out.push({ code: "D011", path: [...path, "rejected", rn, k], message: `rejected '${rn}': ${k} must be text, not ${describe(r[k])}.`, tip: `${k}: "…"` });
      }
    }
    if (c.slots === undefined) continue;
    if (!isPlainObject(c.slots)) { out.push({ code: "D011", path: [...path, "slots"], message: `construct '${cn}': slots must be an object of named slots.`, tip: "slots: { … }" }); continue; }
    for (const [sn, s] of Object.entries(c.slots)) {
      if (KIT_METHODS.includes(sn)) out.push({ code: "D010", path: [...path, "slots", sn], message: `slot '${cn}.${sn}' takes the name of a method every builder has.`, tip: `rename it; ${listed([...KIT_METHODS])} are the kit's` });
      if (PROBES.includes(sn)) out.push({ code: "D018", path: [...path, "slots", sn], message: `slot '${cn}.${sn}' takes a name that runtimes and test libraries probe on every object (${listed([...PROBES])}); the method could never be called.`, tip: `rename it` });
      checkSlot(s, cx, [...path, "slots", sn], `slot '${cn}.${sn}'`, out);
    }
  }

  for (const cn of names) collideKeys(cs, cn, cn === def.root, out);
  checkWithin(cs, shapes, out);
  checkSeams(dialect, cs, shapes, programNs, out);
  checkHeld(cs, shapes, out);
  checkFamilies(dialect, cs, shapes, { declared: programNs, held: heldNamespaces(cs), scoped: scopedNamespaces(cs) }, out);

  // The slot that declares the Program's params: a root decl slot whose first argument is the param's name and
  // whose second is its declaration (its `value` the default a build-time read gets).
  if (def.params !== undefined) {
    const p = def.params;
    const rootSlots = typeof def.root === "string" && cs[def.root] && isPlainObject(cs[def.root].slots) ? cs[def.root].slots : {};
    const s = isPlainObject(p) && typeof p.slot === "string" && Object.hasOwn(rootSlots, p.slot) ? rootSlots[p.slot] : null;
    if (isPlainObject(p)) checkKeys(p, ["slot"], ["slot"], ["params"], "params", out);
    if (!(isPlainObject(s) && s.kind === "decl" && Array.isArray(s.args) && s.args.length === 2 && kindOf(s.args[0]) === "name" && kindOf(s.args[1]) === "data")) {
      out.push({ code: "D011", path: ["params"], message: `params must be { slot } naming a slot of the root construct that takes a name and a declaration, (name("param"), data(ParamShape)), not ${describe(p)}.`, tip: `params: { slot: "param" }, with param: { kind: "decl", args: [name("param"), data({ value: "number" })], as: "params" } on the root` });
    }
  }

  for (const cn of names) {
    const slots = isPlainObject(cs[cn].slots) ? Object.keys(cs[cn].slots) : [];
    for (const child of names.filter((n) => cs[n].parent === cn && slots.includes(n))) out.push({ code: "D010", path: ["constructs", cn, "slots", child], message: `construct '${cn}' has a slot '${child}' and a child construct of that name.`, tip: `rename the slot or the construct` });
    if (cs[cn].parent === undefined) continue;
    const own = ownMethods(cs, cn);
    for (const a of ancestors(cs, cn)) {
      for (const m of ownMethods(cs, a)) if (own.includes(m)) out.push({ code: "D010", path: ["constructs", cn, "slots", m], message: `construct '${cn}' has a method '${m}', and so does its ${a === cs[cn].parent ? "parent" : "ancestor"} '${a}'; a child's builder also has every method of its parent, so the two would clash.`, tip: `rename '${m}' in '${cn}' or in '${a}'` });
    }
  }
  return out;
}

/**
 * Whether an argument spec is or holds a lambda (through opt, rest, data shapes and shape names).
 * @param {unknown} spec @param {Record<string, unknown>} shapes
 * @returns {boolean}
 */
function holdsLambda(spec, shapes) {
  let held = false;
  eachTag(spec, shapes, (t) => { if (t[TAG] === "lambda") held = true; });
  return held;
}

/**
 * The Grammar's `shapes`: an object of shapes, each under an identifier that is not a kit shape name (D011); each a
 * shape, or `data(shape, { depth })` with a whole depth up to the kit's ceiling, on a shape that holds itself (D011);
 * and none that cannot stop (D036, validate-shapes.js).
 * @param {unknown} given  the key as written @param {Record<string, unknown>} shapes @param {Cx} cx @param {Problem[]} out
 */
function checkShapes(given, shapes, cx, out) {
  if (given !== undefined && !isPlainObject(given)) out.push({ code: "D011", path: ["shapes"], message: `shapes must be an object of shapes, each under a name of yours, not ${describe(given)}.`, tip: 'shapes: { <node>: { <field>: "number", "<inside>?": listOf("<node>") } }' });
  for (const [n, entry] of Object.entries(shapes)) {
    const path = ["shapes", n];
    if (SHAPE_NAMES.includes(n)) out.push({ code: "D011", path, message: `shape '${n}': '${n}' is a kit shape name, so a shape of yours cannot take it.`, tip: `rename it; ${listed([...SHAPE_NAMES])} are the kit's` });
    else if (!IDENT.test(n)) out.push({ code: "D011", path, message: `shape '${n}': '${n}' is not an identifier, and a shape name is one.`, tip: "use letters, digits, _ and $, not starting with a digit" });
    checkShape(entry, cx, path, `shape '${n}'`, out, true);
  }
  // a kit name is refused above; left in, a "number" inside it would read as the shape holding itself
  const { problems, recursive } = cannotStop(Object.fromEntries(Object.entries(shapes).filter(([n]) => !SHAPE_NAMES.includes(n))));
  out.push(...problems);
  for (const [n, entry] of Object.entries(shapes)) {
    const depth = /** @type {any} */ (tagged(entry)?.[TAG] === "data" ? /** @type {T.DataTag} */ (entry).opts : undefined)?.depth;
    if (validDepth(depth) && !recursive.has(n)) out.push({ code: "D011", path: ["shapes", n], message: `shape '${n}' does not hold itself, so depth means nothing on it.`, tip: `remove depth, or hold "${n}" inside it: "<key>?": listOf("${n}")` });
  }
}

/** Whether a shapes entry's depth is one the kit takes: a whole number from 1 to the ceiling. @param {unknown} d */
const validDepth = (d) => typeof d === "number" && Number.isInteger(d) && d >= 1 && d <= DEPTH_CEILING;

/**
 * D017: two things of one construct that the record would put under one key. The keys are the opening
 * arguments' (as, else namespace or name), the child constructs', a by-slot slot's (as, else its name),
 * `units` when it has a unit slot or is the root (which takes the top-level bindings `.build({ scope })` resolves),
 * and `calls` for a record: "calls" construct.
 * @param {Record<string, any>} cs @param {string} cn @param {boolean} isRoot @param {Problem[]} out
 */
function collideKeys(cs, cn, isRoot, out) {
  const c = cs[cn];
  /** @type {Map<string, Array<{ who: string, explicit: boolean, kind: "opening" | "child" | "slot" | "units" | "calls" }>>} */
  const keys = new Map();
  const put = (/** @type {string} */ key, /** @type {string} */ who, /** @type {boolean} */ explicit, /** @type {"opening" | "child" | "slot" | "units" | "calls"} */ kind) => keys.set(key, [...(keys.get(key) ?? []), { who, explicit, kind }]);
  if (Array.isArray(c.opens)) c.opens.forEach((/** @type {unknown} */ spec, /** @type {number} */ i) => { if (kindOf(spec)) put(String(openKey(/** @type {T.Tagged} */ (spec), i)), `opening argument ${i + 1}`, Boolean(/** @type {any} */ (spec).as), "opening"); });
  for (const n of Object.keys(cs).filter((x) => cs[x].parent === cn)) put(n, `child construct '${n}'`, false, "child");
  if (isRoot) put("units", "the Program's units (its helpers and constants, the top-level bindings its lambdas read among them)", false, "units");
  if (isRoot) put("reads", "the params build-time code read (kept by run)", false, "units");
  if (c.record === "calls") put("calls", "the calls", false, "calls");
  else for (const [sn, s] of Object.entries(isPlainObject(c.slots) ? c.slots : {})) {
    if (!isPlainObject(s)) continue;
    if (s.kind === "unit") { if (!keys.get("units")?.some((w) => w.kind === "units")) put("units", `unit slots`, false, "units"); }
    else put(typeof s.as === "string" ? s.as : sn, `slot '${sn}'`, typeof s.as === "string", "slot");
  }
  for (const [key, who] of keys) {
    // a plain slot against a child of its name is D010's
    if (who.length < 2 || who.every((w) => !w.explicit && (w.kind === "slot" || w.kind === "child"))) continue;
    out.push({ code: "D017", path: ["constructs", cn], message: `construct '${cn}': ${who.map((w) => w.who).join(" and ")} would all be the record key '${key}'; the record keeps only one.`, tip: `give one of them another as: key` });
  }
}

/**
 * @param {unknown} s @param {Cx} cx @param {Array<string | number>} path @param {string} where @param {Problem[]} out
 */
function checkSlot(s, cx, path, where, out) {
  if (!isPlainObject(s)) { out.push({ code: "D014", path, message: `${where} must be an object with a kind.`, tip: `{ kind: "decl", args: [ … ] }` }); return; }
  checkKeys(s, SLOT_KEYS, [], path, where, out);
  if (typeof s.kind !== "string" || !SLOT_KINDS.includes(s.kind)) {
    out.push({ code: "D014", path: [...path, "kind"], message: `${where} has ${"kind" in s ? `kind ${describe(s.kind)}` : "no kind"}; a slot's kind is decl or unit.${typeof s.kind === "string" ? didYouMean(s.kind, SLOT_KINDS) : ""}`, tip: `kind: "decl" (arguments, lambdas among them) or "unit" (a .fn or .const)` });
  }
  if (s.kind === "decl") {
    if (s.args === undefined) out.push({ code: "D011", path, message: `${where}: a decl slot needs args.`, tip: "args: [ … ]" });
    else checkSpecs(s.args, cx, [...path, "args"], `${where}, args`, out);
  }
  if (s.kind === "unit" && s.unit !== "fn" && s.unit !== "const") out.push({ code: "D011", path: [...path, "unit"], message: `${where}: a unit slot's unit must be "fn" or "const", not ${describe(s.unit)}.`, tip: `unit: "fn"` });
  for (const k of ["once", "required"]) if (s[k] !== undefined && typeof s[k] !== "boolean") out.push({ code: "D011", path: [...path, k], message: `${where}: ${k} must be true or false.`, tip: `${k}: true` });
  if (s.as !== undefined && typeof s.as !== "string") out.push({ code: "D011", path: [...path, "as"], message: `${where}: as must be a string, the record key.`, tip: `as: "params"` });
  if (s.check !== undefined && typeof s.check !== "function") out.push({ code: "D011", path: [...path, "check"], message: `${where}: check must be a function (call, ctx) => ….`, tip: "check(call, ctx) { … }" });
}

/**
 * @param {unknown} specs @param {Cx} cx @param {Array<string | number>} path @param {string} where @param {Problem[]} out
 */
function checkSpecs(specs, cx, path, where, out) {
  if (!Array.isArray(specs)) { out.push({ code: "D011", path, message: `${where} must be a list of argument specs.`, tip: `[name("table"), data("number")]` }); return; }
  specs.forEach((spec, i) => {
    const k = kindOf(spec);
    if ((k === "opt" || k === "rest") && i !== specs.length - 1 && !(k === "opt" && specs.slice(i + 1).every((x) => kindOf(x) === "opt" || kindOf(x) === "rest"))) {
      out.push({ code: "D015", path, message: `${where}, argument ${i + 1}: ${k}() must come last${k === "opt" ? " (only other optional arguments may follow it)" : ""}.`, tip: `move ${k}(…) to the end` });
    }
    checkSpec(spec, cx, path, `${where}, argument ${i + 1}`, out, false);
  });
}

/**
 * @param {unknown} spec @param {Cx} cx @param {Array<string | number>} path @param {string} where @param {Problem[]} out @param {boolean} inner
 */
function checkSpec(spec, cx, path, where, out, inner) {
  const bad = (/** @type {string} */ m, /** @type {string} */ tip) => out.push({ code: "D011", path, message: `${where}: ${m}`, tip });
  const s = tagged(spec);
  if (s?.[TAG] === "data" && isPlainObject(s.opts) && "depth" in s.opts) { bad(DEPTH_ELSEWHERE, DEPTH_TIP); return; }
  if (s && "opts" in s && s.opts !== undefined && s[TAG] !== "program" && s[TAG] !== "handle") {
    const keys = SPEC_OPTIONS[/** @type {string} */ (s[TAG])] ?? ["as"];
    const o = s.opts;
    if (!(isPlainObject(o) && Object.keys(o).every((key) => keys.includes(key)) && (!("as" in o) || typeof /** @type {any} */ (s).as === "string"))) {
      bad(`${String(s[TAG])}()'s last argument may only be { ${keys.join(", ")} }, each optional; as is the record key, a string.`,s[TAG] === "name" ? `name("flow", { within: "account" })` : `ref("table", { as: "from" })`);
    }
  }
  switch (s?.[TAG]) {
    case "name": if (s.count > 1 || (s.ns !== undefined && typeof s.ns !== "string")) bad("name() takes at most one namespace string.", `name("table") or name()`); return;
    case "ref": if (s.count !== 1 || typeof s.ns !== "string") bad("ref() takes the namespace it refers to, as one string.", `ref("table")`); return;
    case "lambda": checkLambda(s.convention, s.count, cx.conventions, path, where, out); return;
    case "program": checkProgram(s, bad); return;
    case "handle": checkHandle(s, bad); return;
    case "data":
      if (s.count !== 1) bad(s.count === 0 ? "data() has no shape." : "data() takes one shape.", `data("number"), data({ value: "number" }) or data(oneOf(…))`);
      else { checkShape(s.shape, cx, path, where, out); checkBounds(s, path, where, out); }
      return;
    case "opt": case "rest": {
      const of = s[TAG] === "opt" ? /** @type {T.OptTag} */ (s).of : /** @type {T.RestTag} */ (s).spec;
      if (holdsItself(s)) out.push({ code: "D036", path, message: `${where}: this ${s[TAG]}() holds itself.`, tip: `${s[TAG]}() takes one argument spec, such as ${s[TAG]}(data("string")): build each spec anew rather than setting one inside itself` });
      else if (inner || kindOf(of) === "opt" || kindOf(of) === "rest") bad(`${s[TAG]}() cannot hold another opt() or rest().`, `${s[TAG]}(data("string"))`);
      else if (s[TAG] === "rest" && /** @type {T.RestTag} */ (s).count !== 1) bad("rest() takes one argument spec.", `rest(data("string"))`);
      else if (s[TAG] === "rest" && isPlainObject(s.opts) && s.opts.min !== undefined && !(typeof s.opts.min === "number" && Number.isInteger(s.opts.min) && s.opts.min >= 1)) bad(`rest()'s min must be a whole number of at least 1, not ${describe(s.opts.min)}.`, `rest(data("string"), { min: 1 })`);
      else if (kindOf(of) === "name") bad(`${s[TAG]}(name()) would declare a name only sometimes.`, "declare names with a required name() argument");
      else if (kindOf(of) === "program") bad(`${s[TAG]}(program()) would hold a Program only sometimes: program() is the first argument of its slot.`, "take the Program with a required program() argument, first in a slot of its own");
      else checkSpec(of, cx, path, where, out, true);
      return;
    }
  }
  bad(`${describe(spec)} is not an argument spec.`, "use name(ns), ref(ns), data(shape), lambda(convention), program(ns), handle(side, { of }), opt(spec) or rest(spec)");
}

/**
 * @param {unknown} convention @param {number} count @param {string[]} conventions @param {Array<string | number>} path @param {string} where @param {Problem[]} out
 */
function checkLambda(convention, count, conventions, path, where, out) {
  if (count !== 1 || typeof convention !== "string" || !conventions.includes(convention)) {
    out.push({ code: "D009", path, message: `${where}: lambda(${describe(convention)}) names no slot convention the Dialect declares.${typeof convention === "string" ? didYouMean(convention, conventions) : ""}`, tip: `lambda(one of ${listed(conventions)}), or declare the convention in the Dialect's slots` });
  }
}

/**
 * A number shape's bounds (D011): only on "number", each of min and max a finite number with min at most max,
 * whole true or false. Unknown keys are refused with the options.
 * @param {T.DataTag} s @param {Array<string | number>} path @param {string} where @param {Problem[]} out
 */
function checkBounds(s, path, where, out) {
  const o = isPlainObject(s.opts) ? s.opts : {};
  const given = BOUNDS.filter((k) => o[k] !== undefined);
  if (!given.length) return;
  const bad = (/** @type {string} */ m, /** @type {string} */ tip) => out.push({ code: "D011", path, message: `${where}: ${m}`, tip });
  if (s.shape !== "number") { bad(`only a number shape takes min, max and whole, not ${describe(s.shape)}.`, `data("number", { min: 0 })`); return; }
  for (const k of ["min", "above", "max", "below"]) if (o[k] !== undefined && !(typeof o[k] === "number" && Number.isFinite(o[k]))) bad(`its ${k} must be a finite number, not ${describe(o[k])}.`, `data("number", { ${k}: 0 })`);
  if (o.whole !== undefined && typeof o.whole !== "boolean") bad(`its whole must be true or false, not ${describe(o.whole)}.`, `data("number", { whole: true })`);
  if (o.whole === true && typeof o.min === "number" && typeof o.max === "number" && o.min <= o.max && Math.ceil(o.min) > Math.floor(o.max)) bad(`no whole number lies between its min ${o.min} and its max ${o.max}, so no value fits.`, "widen min..max to include an integer, or drop whole");
  if (typeof o.min === "number" && typeof o.max === "number" && o.min > o.max) bad(`its min ${o.min} is above its max ${o.max}, so no value fits.`, `data("number", { min: ${o.max}, max: ${o.min} })`);
  // the tightest lower and upper bound, each with whether the bound's own value is allowed; none may leave no value
  /** @type {Array<[string, number, boolean]>} */
  const lows = [["min", o.min, true], ["above", o.above, false]].filter((x) => typeof x[1] === "number").map((x) => /** @type {[string, number, boolean]} */ (x));
  /** @type {Array<[string, number, boolean]>} */
  const highs = [["max", o.max, true], ["below", o.below, false]].filter((x) => typeof x[1] === "number").map((x) => /** @type {[string, number, boolean]} */ (x));
  const lo = lows.sort((x, y) => y[1] - x[1] || Number(x[2]) - Number(y[2]))[0];
  const hi = highs.sort((x, y) => x[1] - y[1] || Number(x[2]) - Number(y[2]))[0];
  const exclusive = (lo && !lo[2]) || (hi && !hi[2]);
  if (!lo || !hi || !exclusive) return;
  if (lo[1] > hi[1] || (lo[1] === hi[1] && !(lo[2] && hi[2]))) { bad(`no value lies between its ${lo[0]} ${lo[1]} and its ${hi[0]} ${hi[1]}, so no value fits.`, "widen the bounds: above and below leave out their own value"); return; }
  // whole: the first and the last whole number the two bounds allow (min and max alone are judged above)
  const first = lo[2] ? Math.ceil(lo[1]) : Math.floor(lo[1]) + 1;
  const last = hi[2] ? Math.floor(hi[1]) : Math.ceil(hi[1]) - 1;
  if (o.whole === true && first > last) bad(`no whole number lies between its ${lo[0]} ${lo[1]} and its ${hi[0]} ${hi[1]}, so no value fits.`, "widen the bounds to include an integer, or drop whole");
}

const DEPTH_ELSEWHERE = "depth is set where the shape is declared: only an entry of the Grammar's shapes takes it.";
const DEPTH_TIP = "shapes: { <node>: data(<shape>, { depth: <max> }) }, then data(\"<node>\") here";

/**
 * A data shape: a shape name (the kit's, or one the Grammar's shapes declare), an object of shapes (keys may end in
 * `?`), oneOf, enumOf, recordOf, listOf, ref, lambda, and data("number", { bounds }). A shape object met inside itself
 * is D036 and is not entered again. `entry`: the shape is an entry of the Grammar's shapes, where data() takes `depth`.
 * @param {unknown} shape @param {Cx} cx @param {Array<string | number>} path @param {string} where @param {Problem[]} out @param {boolean} [entry]
 */
function checkShape(shape, cx, path, where, out, entry = false) {
  const bad = (/** @type {string} */ m, /** @type {string} */ tip) => out.push({ code: "D011", path, message: `${where}: ${m}`, tip });
  const forms = `use ${listed([...SHAPE_NAMES])}, a name the Grammar's shapes declare, an object of shapes, oneOf, enumOf, recordOf, listOf, ref, handle or lambda`;
  if (typeof shape === "string") {
    if (!SHAPE_NAMES.includes(shape) && !cx.names.includes(shape)) bad(`'${shape}' is not a shape name.${didYouMean(shape, [...SHAPE_NAMES, ...cx.names])}`, forms);
    return;
  }
  if (shape === null || typeof shape !== "object") { bad(`${describe(shape)} is not a shape.`, forms); return; }
  if (cx.inside.has(shape)) {
    out.push({ code: "D036", path, message: `${where}: this shape object holds itself.`, tip: 'declare it in shapes and name it: shapes: { <node>: { …, "<key>?": listOf("<node>") } }, then data("<node>")' });
    return;
  }
  cx.inside.add(shape);
  checkShapeParts(shape, cx, path, where, out, entry, bad, forms);
  cx.inside.delete(shape);
}

/**
 * checkShape, for a shape that is an object or a helper's value and is not inside itself.
 * @param {object} shape @param {Cx} cx @param {Array<string | number>} path @param {string} where @param {Problem[]} out @param {boolean} entry
 * @param {(m: string, tip: string) => void} bad @param {string} forms
 */
function checkShapeParts(shape, cx, path, where, out, entry, bad, forms) {
  if (isPlainObject(shape)) { for (const [key, v] of Object.entries(shape)) checkShape(v, cx, path, `${where}, key '${key}'`, out); return; }
  const s = tagged(shape);
  switch (s?.[TAG]) {
    case "oneOf":
      if (s.of.length < 2) bad("oneOf() needs at least two shapes.", "oneOf(a, b, …)");
      for (const x of s.of) checkShape(x, cx, path, where, out);
      return;
    case "enum":
      if (!(Array.isArray(s.values) && s.values.length > 0 && s.values.every((v) => typeof v === "string" || typeof v === "number"))) bad("enumOf() takes a non-empty list of strings or numbers.", `enumOf(["a", "b"])`);
      return;
    case "recordOf": checkShape(s.of, cx, path, where, out); return;
    case "listOf": {
      const o = s.opts;
      if (s.count !== 1) bad(s.count === 0 ? "listOf() has no shape." : "listOf() takes one shape.", `listOf("string")`);
      else if (o !== undefined && !(isPlainObject(o) && Object.keys(o).every((k) => k === "min"))) bad("listOf()'s last argument may only be { min }, the fewest items the list takes.", `listOf("string", { min: 1 })`);
      else if (isPlainObject(o) && o.min !== undefined && !(typeof o.min === "number" && Number.isInteger(o.min) && o.min >= 1)) bad(`listOf()'s min must be a whole number of at least 1, not ${describe(o.min)}.`, `listOf("string", { min: 1 })`);
      if (s.count >= 1) checkShape(s.of, cx, path, where, out);
      return;
    }
    case "ref": if (s.count !== 1 || typeof s.ns !== "string") bad("ref() takes the namespace it refers to, as one string.", `ref("table")`); return;
    case "lambda": checkLambda(s.convention, s.count, cx.conventions, path, where, out); return;
    case "handle": checkHandle(s, bad); return;
    case "program": bad("program() declares a name, and a value inside a shape declares none.", `take the Program with a slot, args: [program("${String(s.ns)}")], and name it here with ref("${String(s.ns)}")`); return;
    case "data": {
      // a bounded number inside a shape: data("number", { min: 0 }); a key inside a shape has no record key
      const takes = entry ? [...BOUNDS, "depth"] : BOUNDS;
      const o = s.opts;
      if (s.count !== 1) bad(s.count === 0 ? "data() has no shape." : "data() takes one shape.", `data("number", { min: 0 })`);
      else if (!entry && isPlainObject(o) && "depth" in o) bad(DEPTH_ELSEWHERE, DEPTH_TIP);
      else if (o !== undefined && !(isPlainObject(o) && Object.keys(o).every((k) => takes.includes(k)))) bad(`data() ${entry ? "on a shapes entry" : "inside a shape"} takes only { ${takes.join(", ")} }: a value inside a shape has no record key of its own.`, `data("number", { min: 0 })`);
      else {
        if (isPlainObject(o) && o.depth !== undefined && !validDepth(o.depth)) bad(`depth must be a whole number from 1 to ${DEPTH_CEILING} (the kit's limit), not ${describe(o.depth)}.`, `data(<shape>, { depth: <max> })`);
        checkShape(s.shape, cx, path, where, out);
        checkBounds(s, path, where, out);
      }
      return;
    }
  }
  bad(`${describe(shape)} is not a shape.`, forms);
}
