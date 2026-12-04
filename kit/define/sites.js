// Argument addresses (project/2026-11-27-controls-draft.md, requirement 8): one argument of one builder call, named by
// the call's Ref id (kit/define's README, "Ref ids": `<tag>.<slot>`, `#<n>` unless the slot is once), `:<i>` and a path
// (`.key`, `[i]`). `siteOf(record, target)` finds a target's call in a built record, with where the builder made it
// and the argument's Grammar bounds; `overrideCall` puts a value in at one call as the builder makes it, for
// `run(fn, { args })`. Every call has an id and a site, a call of literals alone
// included: the record keeps each call's place (record.js's LOCS) and lowering numbers every call (lower.js's
// instancesOf), so nothing here needs a lambda.

import { TAG, tagged } from "./tags.js";
import { branchOf } from "./shapes.js";
import { instancesOf } from "./lower.js";
import { instanceName, matchArgs } from "./record.js";

/** @import { Loc } from "../parse/ast.js" */

/** The Grammar each built record came from, so a record alone names its calls. @type {WeakMap<object, any>} */
export const GRAMMARS = new WeakMap();
/**
 * What an override replaced: by Program (overrideCall), then by the record it builds (grammar.js), each overridden
 * argument's value before the override, keyed `<tag>.<slot>[#<n>]:<i>`, and each param's declared value that
 * `run(fn, { values })` replaced, keyed `param.<name>`. So a preview's record still says what its
 * text holds at the call, and write-back can tell a stale text (H012) from a preview. @type {WeakMap<object, Map<string, unknown>>}
 */
export const REPLACED = new WeakMap();
/**
 * The records built together with each record, one for each Program its file made: a composition's parts and the
 * Programs they hold, or a file's returned Program and the ones it holds (`run`). A helper that
 * makes two of them makes both's calls at one place, so siteOf counts the calls at a place across all of them.
 * @type {WeakMap<object, object[]>}
 */
export const BUILT_WITH = new WeakMap();
/**
 * The records of the Programs each record's Program holds, itself or through one it holds (`run` sets it). A holder's
 * record holds none of their calls, and a target of the holder's part may be in one. @type {WeakMap<object, object[]>}
 */
export const HELD = new WeakMap();
/**
 * The argument overrides a record was built with (`run`'s `args`): the values by Argument address, and `at`, the place
 * in the text of the call each address reached. Plain data, so a run's log carries it and a replay builds as the live
 * run did.
 * @typedef {{ args: Record<string, unknown>, at: Record<string, string> }} Overridden
 */
/** @type {WeakMap<object, { args: Record<string, unknown>, at?: Record<string, string> }>} */
const OVERRIDDEN = new WeakMap();

/** Says what a record was built with. @param {object} record @param {{ args: Record<string, unknown>, at?: Record<string, string> }} held */
export const noteOverridden = (record, held) => { OVERRIDDEN.set(record, held); };

/** What a record was built with, or undefined for one built with no override. @param {object} record @returns {Overridden | undefined} */
export function overriddenBy(record) {
  const held = OVERRIDDEN.get(record);
  // the places are found when first asked for: a preview nothing asks of costs no search
  if (held && !held.at) held.at = Object.fromEntries(Object.keys(held.args).map((a) => [a, placeOf(record, a) ?? ""]));
  return /** @type {Overridden | undefined} */ (held);
}

/** Where the text makes the call an address reaches in a record: its slot, line and column. @param {object} record @param {string} address */
function placeOf(record, address) {
  const s = fileSiteOf(/** @type {Record<string, any>} */ (record), `arg.${address}`);
  return s ? `${s.slot}@${s.loc.start.line}:${s.loc.start.column}${s.after ? "+" : ""}` : null;
}

/** The address under which `record` has the call the text makes at `place`, or null when it has none, or several and none is `address`. @param {object} record @param {string} address @param {string} place */
function addressAt(record, address, place) {
  if (placeOf(record, address) === place) return address;
  const a = parseAddress(address);
  if (!a || a.n === null) return null;
  const from = `.${a.slot}#${a.n}:`;
  const programs = [record, ...(HELD.get(record) ?? [])].filter((r) => GRAMMARS.has(r)).map((r) => instancesOf(GRAMMARS.get(r), /** @type {Record<string, any>} */ (r)));
  /** @type {string[]} */
  const found = [];
  // every call of the slot is asked, one that lacks the argument included: a later one may have it
  for (let n = 0; programs.some((instances) => callNamed(instances, { ...a, n })); n++) {
    const other = address.replace(from, `.${a.slot}#${n}:`);
    if (placeOf(record, other) === place) found.push(other);
  }
  return found.length === 1 ? found[0] : null;
}

/**
 * Overrides as the same Program built again takes them: each at the address `record` has its call under (a param that
 * adds or removes calls before it moves its `#<n>`), with those whose call `record` does not make left out.
 * @param {object} record @param {Overridden} held @returns {Record<string, unknown>}
 */
export function followOverrides(record, held) {
  return Object.fromEntries(Object.entries(held.args).flatMap(([address, value]) => {
    const to = addressAt(record, address, held.at[address]);
    return to === null ? [] : [[to, value]];
  }));
}

/** The addresses of `before` whose edit `after` does not hold: the same call's same argument, by whatever address. @param {Overridden} before @param {Overridden | undefined} after */
export function overridesLost(before, after) {
  const edit = (/** @type {Overridden} */ o, /** @type {string} */ a) => `${o.at[a]}${a.slice(a.lastIndexOf(":"))}`;
  const kept = new Set(Object.keys(after?.args ?? {}).map((a) => edit(/** @type {Overridden} */ (after), a)));
  return Object.keys(before.args).filter((a) => !kept.has(edit(before, a)));
}

/** The key of one argument of one call. @param {{ tag: string, slot: string, n: number | null, arg: number }} a */
const argKey = (a) => `${a.tag}.${a.slot}${a.n === null ? "" : `#${a.n}`}:${a.arg}`;

const ADDRESS = /^(.+)\.([A-Za-z_$][\w$]*)(?:#(\d+))?:(\d+)((?:\.[A-Za-z_$][\w$]*|\[\d+\])*)$/;

/**
 * An Argument address, read: the instance's tag, the slot, the call's index (null for a once slot), the argument and
 * the path into it. Null when the text is not an address.
 * @param {string} address
 * @returns {{ tag: string, slot: string, n: number | null, arg: number, path: Array<string | number> } | null}
 */
export function parseAddress(address) {
  const m = typeof address === "string" ? ADDRESS.exec(address) : null;
  if (!m) return null;
  const path = [...m[5].matchAll(/\.([A-Za-z_$][\w$]*)|\[(\d+)\]/g)].map((p) => (p[1] !== undefined ? p[1] : Number(p[2])));
  return { tag: m[1], slot: m[2], n: m[3] === undefined ? null : Number(m[3]), arg: Number(m[4]), path };
}

/**
 * A site: where the builder made the call, the argument and path, its value in the record, its Grammar bounds
 * (`min`, `max`, `above`, `below`, `whole` of a number shape, found through a `oneOf` by the branch the value took and
 * through a shape name), and how many calls the record holds at that one place, with the records
 * of the composition it was built in (more than one: a call in a loop or a helper called twice, also one that makes
 * two parts, or a part and a held Program, whose argument is not one value). A param's site is its declaration's
 * call, with the param's own bounds, its `value` the path. `slot` is the call's slot (the method the text calls), and
 * `source` the value the text held there when the record was built: `value`, unless the record is a preview built
 * with that argument overridden (`run(fn, { args })`) or a param's value (`run(fn, { values })`), whose text still holds the
 * value before the override. `callArgs` is the call's arguments as the text holds them, each override undone: what write-back
 * compares the call's other literals with, so a call that moved onto a neighbor is found.
 * @typedef {{ file: string, loc: Loc, after?: true, slot: string, arg: number, path: Array<string | number>, value: unknown, source: unknown, callArgs: unknown[], calls: number, min?: number, max?: number, above?: number, below?: number, whole?: boolean, param?: string }} Site
 */

/**
 * The tags of a record's instances, in record order: each its name, or `<name>~2`, `~3`, … for a repeat.
 * @param {Array<{ name: string }>} instances
 */
function tagsOf(instances) {
  const used = new Set();
  return instances.map((inst) => {
    let tag = inst.name;
    for (let n = 2; used.has(tag); n++) tag = `${inst.name}~${n}`;
    used.add(tag);
    return tag;
  });
}

/** The spec of argument `i` of a slot: its own, or a rest's. @param {any[]} specs @param {number} i */
function specAt(specs, i) {
  let k = 0;
  for (const s of specs) {
    if (s?.[TAG] === "rest") return tagged(s.spec);
    if (k === i) return s?.[TAG] === "opt" ? tagged(s.of) : s;
    k++;
  }
  return undefined;
}

/**
 * The bounds at a path into a spec: a data tag's shape walked by the path, and the number shape's options it ends on.
 * A shape name is the shape the Grammar declares under it, and a `oneOf` is the branch the value there took, so the
 * walk follows the argument's value down the path. A path that ends on a list (of numbers, or of lists of them) takes
 * its element's bounds, which hold per component: a translate Grip on a position clamps each coordinate.
 * @param {unknown} spec @param {Array<string | number>} path @param {unknown} value  the argument, as the record holds it
 * @param {Record<string, unknown>} [shapes]  the Grammar's named shapes
 * @returns {{ min?: number, max?: number, above?: number, below?: number, whole?: boolean }}
 */
function boundsAt(spec, path, value, shapes) {
  /** @type {any} */
  let s = spec;
  /** @type {any} */
  let v = value;
  /** @type {Record<string, any> | undefined} */
  let opts;
  // the names resolved at this place: a list of a shape that is a list of itself has no element to end on
  let named = new Set();
  const rest = [...path];
  for (;;) {
    if (typeof s === "string" && shapes && Object.hasOwn(shapes, s)) {
      if (named.has(s)) return {};
      named.add(s);
      opts = undefined;
      s = shapes[s];
      continue;
    }
    const t = /** @type {any} */ (tagged(s));
    if (t?.[TAG] === "data") { opts = t.opts; s = t.shape; continue; }
    if (t?.[TAG] === "opt") { s = t.of; continue; }
    if (t?.[TAG] === "oneOf") {
      const taken = branchOf(t.of, v, shapes);
      if (taken === undefined) return {};
      opts = undefined;
      s = taken;
      continue;
    }
    if (!rest.length && t?.[TAG] === "listOf") { opts = undefined; s = t.of; v = Array.isArray(v) ? v[0] : undefined; continue; }
    if (!rest.length) break;
    const key = /** @type {string | number} */ (rest.shift());
    opts = undefined;
    named = new Set();
    v = v !== null && typeof v === "object" ? v[key] : undefined;
    if (t?.[TAG] === "listOf" || t?.[TAG] === "recordOf") s = t.of;
    else if (s !== null && typeof s === "object" && !t) s = s[key] ?? s[`${key}?`];
    else return {};
  }
  if (!opts) return {};
  const o = opts;
  const numbers = Object.fromEntries(["min", "max", "above", "below"].filter((k) => typeof o[k] === "number").map((k) => [k, o[k]]));
  return { ...numbers, ...(o.whole === true ? { whole: true } : {}) };
}

/** A value at a path, or undefined. @param {unknown} v @param {Array<string | number>} path */
const at = (v, path) => path.reduce((/** @type {any} */ x, k) => (x !== null && typeof x === "object" ? x[k] : undefined), v);

/** Whether two sites are one place: a call placed `after` another (site.js) is not that call's place. @param {{ file: string, loc: Loc, after?: true }} a @param {{ file: string, loc: Loc, after?: true }} b */
const samePlace = (a, b) => a.file === b.file && !a.after === !b.after && a.loc.start.line === b.loc.start.line && a.loc.start.column === b.loc.start.column;

/**
 * The call an address names among a record's instances, whatever its arguments, with its instance's tag, or null.
 * @param {ReturnType<typeof instancesOf>} instances @param {NonNullable<ReturnType<typeof parseAddress>>} a
 */
function callNamed(instances, a) {
  const tags = tagsOf(instances);
  // run's args may write the Program's name and a slash before the tag: on that Program's record it is the same call
  const tag = !tags.includes(a.tag) && a.tag.startsWith(`${tags[0]}/`) ? a.tag.slice(tags[0].length + 1) : a.tag;
  const inst = instances[tags.indexOf(tag)];
  const call = inst?.calls.find((c) => c.slot === a.slot && (c.once ? a.n === null : c.index === a.n));
  return call ? { tag, inst, call } : null;
}

/**
 * Where a target is in a built record: `param.<name>` or `arg.<address>`. Null for a target no call reaches.
 * @param {Record<string, any>} record  what a Program's build (or `run`) gave, as it gave it (a copy has lost its Grammar)
 * @param {string} target
 * @returns {Site | null}
 */
export function siteOf(record, target) {
  const g = GRAMMARS.get(record);
  if (!g || typeof target !== "string") return null;
  const instances = instancesOf(g, record);
  const others = (BUILT_WITH.get(record) ?? []).filter((r) => r !== record && GRAMMARS.has(r));
  const all = [...instances, ...others.flatMap((r) => instancesOf(GRAMMARS.get(r), r))].flatMap((i) => i.calls);
  const count = (/** @type {{ file: string, loc: Loc, after?: true }} */ site) => all.filter((c) => samePlace(c.at, site)).length;
  if (target.startsWith("param.")) {
    const name = target.slice(6);
    const slot = g.def.params?.slot;
    const call = instances[0]?.calls.find((c) => c.slot === slot && c.args[0] === name);
    if (!call) return null;
    const decl = /** @type {Record<string, any>} */ (call.args[1] ?? {});
    return { file: call.at.file, loc: call.at.loc, ...(call.at.after ? { after: call.at.after } : {}), slot: call.slot, arg: 1, path: ["value"], value: decl.value, source: REPLACED.get(record)?.get(target) ?? decl.value, callArgs: [name, REPLACED.get(record)?.has(target) ? { ...decl, value: REPLACED.get(record)?.get(target) } : decl, ...call.args.slice(2)], calls: count(call.at), param: name, ...(typeof decl.min === "number" ? { min: decl.min } : {}), ...(typeof decl.max === "number" ? { max: decl.max } : {}) };
  }
  if (!target.startsWith("arg.")) return null;
  const a = parseAddress(target.slice(4));
  if (!a) return null;
  const found = callNamed(instances, a);
  if (!found || a.arg >= found.call.args.length) return null;
  const { tag, inst, call } = found;
  a.tag = tag; // what an override was recorded under (argKey)
  const s = inst.construct.def.slots?.[call.slot];
  if (!s || s.kind !== "decl") return null;
  const value = at(call.args[a.arg], a.path);
  if (value === undefined && a.path.length) return null;
  const replaced = REPLACED.get(record);
  const source = replaced?.has(argKey(a)) ? at(replaced.get(argKey(a)), a.path) : value;
  return { file: call.at.file, loc: call.at.loc, ...(call.at.after ? { after: call.at.after } : {}), slot: call.slot, arg: a.arg, path: a.path, value, source, callArgs: call.args.map((/** @type {unknown} */ v, /** @type {number} */ i) => (replaced?.has(argKey({ ...a, arg: i })) ? replaced.get(argKey({ ...a, arg: i })) : v)), calls: count(call.at), ...boundsAt(specAt(s.args, a.arg), a.path, call.args[a.arg], g.def.shapes) };
}

/**
 * Where a target of a file's Program is: siteOf on its record, and for an `arg.` address also on the records of the
 * Programs it holds, as `run`'s `args` place an override, so what a page can name it can preview and write back. An
 * address that two of the file's Programs have a call at is null, whether or not both calls have the argument, and
 * `<program>/` before it names one.
 * @param {Record<string, any>} record  the returned Program's, as `run` gave it @param {string} target
 * @returns {Site | null}
 */
export function fileSiteOf(record, target) {
  const held = typeof target === "string" && target.startsWith("arg.") ? HELD.get(record) : undefined;
  const a = held ? parseAddress(target.slice(4)) : null;
  if (!held || !a) return siteOf(record, target);
  const owners = [record, ...held].filter((r) => GRAMMARS.has(r) && callNamed(instancesOf(GRAMMARS.get(r), r), a));
  return owners.length === 1 ? siteOf(/** @type {Record<string, any>} */ (owners[0]), target) : null;
}

/**
 * The calls of a Program not yet built, numbered as its record will be (lower.js's instancesOf): each instance's tag
 * in record order, and each call's index among the calls of its own slot. Unit calls take no number.
 * @param {any} root  the Program's root Instance
 * @returns {Array<{ tag: string, inst: any, call: any, index: number, once: boolean }>}
 */
function numberedCalls(root) {
  /** @type {any[]} */
  const order = [];
  const walk = (/** @type {any} */ inst) => {
    order.push(inst);
    for (const child of inst.construct.children) for (const i of inst.children.filter((/** @type {any} */ x) => x.construct === child)) walk(i);
  };
  walk(root);
  const tags = tagsOf(order.map((i) => ({ name: instanceName(i) })));
  /** @type {Array<{ tag: string, inst: any, call: any, index: number, once: boolean }>} */
  const out = [];
  order.forEach((inst, k) => {
    const slots = /** @type {Record<string, any>} */ (inst.construct.def.slots ?? {});
    if (inst.construct.def.record === "calls") {
      /** @type {Map<string, number>} */
      const seen = new Map();
      for (const call of inst.calls) {
        const index = seen.get(call.slot) ?? 0;
        seen.set(call.slot, index + 1);
        out.push({ tag: tags[k], inst, call, index, once: false });
      }
      return;
    }
    for (const [sn, s] of Object.entries(slots)) {
      if (s.kind === "unit") continue;
      inst.calls.filter((/** @type {any} */ c) => c.slot === sn).forEach((/** @type {any} */ call, /** @type {number} */ index) => out.push({ tag: tags[k], inst, call, index, once: !!s.once }));
    }
  });
  return out;
}

/** A copy of `v` with `value` at `path` (the path must reach an existing place). @param {unknown} v @param {Array<string | number>} path @param {unknown} value */
function put(v, path, value) {
  if (path.length === 0) return value;
  const [k, ...rest] = path;
  if (v === null || typeof v !== "object" || !Object.hasOwn(v, k)) throw new RangeError("no such place");
  const copy = Array.isArray(v) ? [...v] : { ...v };
  /** @type {any} */ (copy)[k] = put(/** @type {any} */ (v)[k], rest, value);
  return copy;
}

/**
 * One address of a build's overrides: its text, read, and its value.
 * @typedef {{ address: string, a: NonNullable<ReturnType<typeof parseAddress>>, value: unknown }} Wanted
 */

/**
 * What one Program met of a build's overrides: its place among the Programs the build made, each of its builder calls
 * in the order made (null for one the builder refused before recording it), and by address the calls its override met
 * (`seen`) and those of them where the value went in (`applied`: the others have no such argument or path).
 * @typedef {{ ordinal: number, calls: Array<object | null>, seen: Map<string, object[]>, applied: Map<string, object[]> }} Met
 */

/**
 * Where each override goes when a first build put one at a call the built record numbers otherwise: by Program (its
 * place among the Programs made), then by builder call (its place among that Program's calls), the addresses.
 * @typedef {Map<number, Map<number, string[]>>} Plan
 */

/**
 * The overrides of one build (`run(fn, { args })`), in force while the Program's code runs.
 * @typedef {{ wanted: Wanted[], plan: Plan | null, programs: Map<object, Met> }} Overrides
 */

/** The overrides in force: the builder asks at every call (overrideCall). Builds are synchronous, so one at a time. @type {Overrides | null} */
let overriding = null;

/**
 * A build's overrides, from values by Argument address. A text that is not an address is skipped: the caller refuses it.
 * @param {Record<string, unknown>} args @param {Plan | null} [plan]  where a first build found each address's call
 * @returns {Overrides}
 */
export function overridesOf(args, plan = null) {
  /** @type {Wanted[]} */
  const wanted = [];
  for (const [address, value] of Object.entries(args)) { const a = parseAddress(address); if (a) wanted.push({ address, a, value }); }
  return { wanted, plan, programs: new Map() };
}

/**
 * Runs a Program file's code with these overrides in force, or with none (null): every builder call it makes
 * meets them (overrideCall). What was in force before is put back after, so a build inside another does not see its overrides.
 * @template R @param {Overrides | null} overrides @param {() => R} fn @returns {R}
 */
export function withOverrides(overrides, fn) {
  const before = overriding;
  overriding = overrides;
  try { return fn(); } finally { overriding = before; }
}

/**
 * A builder call, before its arguments are matched and checked: the arguments with each override of this call put in,
 * so everything the builder does with the call (its shapes, the names it declares, its lambdas, its check, every later
 * call's check and every build-time read) sees the value as if the text held it. Null when no overrides are in force.
 * The call is found by the tag its instance has now; an instance made later can still take that tag (grammar.js's
 * tagOf), which settleOverrides finds and answers with a plan for a second build.
 * @param {object} program  the Program (grammar.js) @param {string} tag  the instance's tag so far
 * @param {string} slot @param {number | null} n  the call's index among its slot's calls, as its Ref id has it; null for a once slot
 * @param {Record<string, any>} s  the slot's definition @param {unknown[]} args  the arguments the text gives
 * @param {Record<string, unknown>} [shapes]  the Grammar's named shapes
 * @param {Set<string>} [held]  the Grammar's program() namespaces
 * @returns {{ args: unknown[], addresses: string[], made(call: object): void } | null}
 */
export function overrideCall(program, tag, slot, n, s, args, shapes, held) {
  const o = overriding;
  if (!o) return null;
  let met = o.programs.get(program);
  if (!met) o.programs.set(program, met = { ordinal: o.programs.size, calls: [], seen: new Map(), applied: new Map() });
  const here = met;
  const seq = here.calls.length;
  here.calls.push(null);
  const planned = o.plan?.get(here.ordinal)?.get(seq);
  const hits = o.plan ? o.wanted.filter((w) => planned?.includes(w.address)) : o.wanted.filter((w) => tagIs(w.a.tag, tag, program) && w.a.slot === slot && w.a.n === n);
  /** @type {string[]} */
  const addresses = [];
  /** @type {string[]} */
  const skipped = [];
  let out = args;
  if (hits.length && s.kind === "decl") {
    // the arguments as the record holds them (lambdas as text): what an address's path is read against, and what
    // the text held, which the record keeps (REPLACED) so a preview's site still says it
    let was = matchArgs(s.args, args, shapes, held).args;
    for (const w of hits) {
      let next;
      try {
        if (w.a.arg >= was.length) throw new RangeError("no such argument");
        next = put(was, [w.a.arg, ...w.a.path], w.value);
      } catch { skipped.push(w.address); continue; }
      const replaced = REPLACED.get(program) ?? new Map();
      const key = argKey({ tag, slot, n, arg: w.a.arg });
      if (!replaced.has(key)) replaced.set(key, was[w.a.arg]);
      REPLACED.set(program, replaced);
      was = /** @type {unknown[]} */ (next);
      out = /** @type {unknown[]} */ (putGiven(out, [w.a.arg, ...w.a.path], w.value));
      addresses.push(w.address);
    }
  } else skipped.push(...hits.map((w) => w.address));
  return {
    args: out,
    addresses,
    made(call) {
      here.calls[seq] = call;
      for (const a of addresses) here.applied.set(a, [...(here.applied.get(a) ?? []), call]);
      for (const a of [...addresses, ...skipped]) here.seen.set(a, [...(here.seen.get(a) ?? []), call]);
    },
  };
}

/**
 * Whether an address's tag names an instance of a Program: the instance's own tag, or that tag after the Program's
 * name and a slash, which tells two Programs of one file apart when both have such a call.
 * @param {string} wanted  the address's tag @param {string} tag  the instance's tag @param {any} program  the Program (grammar.js)
 */
const tagIs = (wanted, tag, program) => wanted === tag || wanted === `${typeof program.heldName === "function" ? program.heldName() : ""}/${tag}`;

/**
 * A copy of the arguments as the text gave them (a lambda still a function) with `value` at `path`. The path was read
 * against the record's form, whose every place the given form has too; a place it lacks is made.
 * @param {unknown} v @param {Array<string | number>} path @param {unknown} value @returns {unknown}
 */
function putGiven(v, path, value) {
  if (path.length === 0) return value;
  const [k, ...rest] = path;
  const copy = Array.isArray(v) ? [...v] : { .../** @type {object} */ (v) };
  /** @type {any} */ (copy)[k] = putGiven(/** @type {any} */ (v)?.[k], rest, value);
  return copy;
}

/**
 * After the code ran: whether each override went in at the call its address names in the Program as built (numbered
 * as its record will be). `missing` are the addresses no call of these Programs took: the host's mistake. `plan` is
 * set instead when an override met another call than the one the built Program gives its address (an instance made
 * later took the tag): the caller builds again with `overridesOf(args, plan)`, which places each override by the
 * order of the calls. A second build that still disagrees is refused: its code did not make the same calls twice.
 * @param {Overrides} overrides @param {any[]} programs  the Programs (grammar.js) the build keeps: run's one
 * @returns {{ missing: string[], plan: Plan | null, shared: Array<{ address: string, names: string[] }> }}  `shared`: each address that calls of several of the Programs took, with those Programs' names; `<name>/<address>` names one of them
 */
export function settleOverrides(overrides, programs) {
  /** @type {Plan} */
  const plan = new Map();
  const reached = new Set();
  /** The Programs that have a call at each address. @type {Map<string, string[]>} */
  const owners = new Map();
  let moved = false;
  for (const program of programs) {
    const met = overrides.programs.get(program);
    if (!met || !program.root) continue;
    const calls = numberedCalls(program.root);
    for (const w of overrides.wanted) {
      const hit = calls.find((c) => tagIs(w.a.tag, c.tag, program) && c.call.slot === w.a.slot && (c.once ? w.a.n === null : c.index === w.a.n));
      if (hit) owners.set(w.address, [...(owners.get(w.address) ?? []), program.heldName()]);
      const seen = met.seen.get(w.address) ?? [];
      if (hit ? seen.length !== 1 || seen[0] !== hit.call : seen.length > 0) moved = true;
      if (!hit) continue;
      if (met.applied.get(w.address)?.includes(hit.call)) reached.add(w.address);
      const seq = met.calls.indexOf(hit.call);
      const byCall = plan.get(met.ordinal) ?? new Map();
      plan.set(met.ordinal, byCall);
      byCall.set(seq, [...(byCall.get(seq) ?? []), w.address]);
    }
  }
  if (moved && overrides.plan) throw new TypeError(`an argument override (${overrides.wanted.map((w) => `'${w.address}'`).join(", ")}) met a call the built Program numbers otherwise, twice: the Program's code does not make the same builder calls each time it runs`);
  if (moved) return { missing: [], plan, shared: [] };
  const shared = [...owners].filter(([, names]) => names.length > 1).map(([address, names]) => ({ address, names }));
  return { missing: overrides.wanted.map((w) => w.address).filter((a) => !reached.has(a)), plan: null, shared };
}
