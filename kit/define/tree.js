// Helpers for checks over a nested value (project/2026-11-29-tree-helpers-draft.md, provisional): the nodes of a
// call's arguments (ctx.nodes), a place inside a call for ctx.error's `at`, and ref(ns, { use }), each declared name
// used once (B018, B019). The nodes are the ones the matcher found (shapes.js's Found.nodes): nothing here reads a
// Grammar's shapes again.

import { TAG, kindOf } from "./tags.js";
import { an } from "./codes.js";
import { refusals, where } from "./shapes.js";
import { eachTag } from "./validate-shapes.js";
import { instanceName } from "./record.js";

/** @import { Loc } from "../parse/ast.js" */

/**
 * One value of a named shape in a call's argument: the value as the record holds it, its shape name (the branch the
 * matcher took), the node that holds it (null at the top of the argument), its depth in nodes (1 at the top), and
 * where it is, which `ctx.error`'s `at` takes.
 * @typedef {{ value: unknown, shape: string, parent: Node | null, depth: number, at: { slot: string, name?: string, index?: number, arg: number, path: Array<string | number>, address: string } }} Node
 */

/**
 * The nodes of one call, parents before children, in the order matched. A call the builder refused (its argument did
 * not fit its shape) has none, so a check needs no guard against a malformed value.
 * @param {string} tag  the instance's tag, for the nodes' Argument addresses
 * @param {any} inst  the builder's Instance @param {any} call  one of its calls
 * @returns {Node[]}
 */
export function nodesOf(tag, inst, call) {
  if (refusals(call.found).length) return [];
  const s = inst.construct.def.slots[call.slot];
  const nth = inst.calls.filter((/** @type {any} */ c) => c.slot === call.slot).indexOf(call);
  const numbered = !(s.once && inst.construct.def.record !== "calls");
  const which = kindOf(s.args?.[0]) === "name" ? { name: call.args[0] } : { index: nth };
  /** @type {Node[]} */
  const out = [];
  // the nodes this one is inside, outermost first: they come parents first, so the nearest is the last still open
  /** @type {Node[]} */
  const open = [];
  for (const n of call.found.nodes) {
    const [arg, ...path] = /** @type {[number, ...Array<string | number>]} */ (n.path);
    const holds = (/** @type {Node} */ p) => p.at.arg === arg && p.at.path.length < path.length && p.at.path.every((k, i) => k === path[i]);
    while (open.length && !holds(open[open.length - 1])) open.pop();
    const parent = open.at(-1) ?? null;
    const address = `arg.${tag}.${call.slot}${numbered ? `#${nth}` : ""}:${arg}${path.map((k) => (typeof k === "number" ? `[${k}]` : `.${k}`)).join("")}`;
    /** @type {Node} */
    const node = { value: path.reduce((/** @type {any} */ x, k) => x?.[k], call.args[arg]), shape: n.shape, parent, depth: parent ? parent.depth + 1 : 1, at: { slot: call.slot, ...which, arg, path, address } };
    out.push(node);
    open.push(node);
  }
  return out;
}

/**
 * The place inside a call that an `at` names with `arg` and `path`, as a diagnostic's path (`[arg, ...path]`); null
 * when it names the call alone. A malformed one is a mistake in the check, so it throws with the check's code.
 * @param {{ arg?: unknown, path?: unknown }} at @param {string} code
 * @returns {Array<string | number> | null}
 */
export function placeIn(at, code) {
  const { arg, path } = at;
  if (arg === undefined && path === undefined) return null;
  if (arg === undefined) throw new Error(`${code}: ctx.error's at has a path and no arg: a path is read inside one argument, { slot, arg, path }`);
  if (!(typeof arg === "number" && Number.isInteger(arg) && arg >= 0)) throw new Error(`${code}: ctx.error's at.arg must be the argument's index, a whole number from 0, not ${JSON.stringify(arg)}`);
  if (path !== undefined && !(Array.isArray(path) && path.every((k) => typeof k === "string" || (typeof k === "number" && Number.isInteger(k) && k >= 0)))) throw new Error(`${code}: ctx.error's at.path must be a list of keys and indexes, not ${JSON.stringify(path)}`);
  return [arg, .../** @type {Array<string | number>} */ (path ?? [])];
}

/**
 * ref(ns, { use }): each use of a declared name through a spec that carries `use`, in the order the Program made its
 * calls (its text's order, whatever instance each call is on). A second use of a name is B018 at the second, saying
 * where the first is; where some spec of the namespace says "once", a declared name with no use is B019 at the call
 * that declared it. A namespace a `within` scopes is judged per instance of that construct. A ref that names nothing
 * is B003's and counts as no use.
 *
 * A call the kit refused for its shape keeps no refs from the part that misfit (a oneOf that fits no form keeps
 * none at all), so the names it used cannot be told from names never used: while such a call could have named a
 * namespace through a `use` ref, no name of that namespace is B019. The refusal is the one thing to fix, and a name
 * still unused once the call fits is said then.
 * @param {any} program  the builder's Program
 * @param {Map<string, string>} uses  the Grammar's namespaces with a `use`, each "once" or "atMostOnce"
 * @param {Map<string, string>} tips  the Grammar's own fix line for a namespace's B019 (ref(ns, { use: "once", tip }))
 * @param {(code: string, message: string, tip: string, at: { file: string, loc: Loc }) => void} report
 */
export function judgeUses(program, uses, tips, report) {
  if (!uses.size) return;
  const titled = (/** @type {any} */ inst) => `${inst.construct.name} '${instanceName(inst)}'`;
  /** @type {Map<Set<string>, Map<string, { where: string, line: number }>>} */
  const used = new Map();
  /** The namespaces' sets a refused call could have named through a `use` ref. @type {Set<Set<string>>} */
  const unsure = new Set();
  /** @type {Map<unknown, Set<string>>} */
  const counted = new Map();
  /** The namespaces a spec list counts the uses of. @param {unknown} specs */
  const countedBy = (specs) => {
    let ns = counted.get(specs);
    if (!ns) {
      const into = ns = new Set();
      for (const spec of Array.isArray(specs) ? specs : []) eachTag(spec, program.g.def.shapes ?? {}, (t) => { if (t[TAG] === "ref" && typeof (/** @type {any} */ (t).opts)?.use === "string") into.add(String(t.ns)); });
      counted.set(specs, ns);
    }
    return ns;
  };
  /** @type {any[]} */
  const instances = program.instances();
  /** @type {Array<{ inst: any, call: any }>} */
  const calls = instances.flatMap((inst) => [inst.openCall, ...inst.calls].map((call) => ({ inst, call })));
  calls.sort((a, b) => (program.order.get(a.call) ?? 0) - (program.order.get(b.call) ?? 0));
  for (const { inst, call } of calls) {
    if (refusals(call.found).length) {
      const specs = call.slot === "(opens)" ? inst.construct.def.opens : inst.construct.def.slots?.[call.slot]?.args;
      for (const ns of countedBy(specs)) unsure.add(program.namespace(ns, inst).set);
    }
    for (const r of call.found.refs) {
      if (r.use === undefined) continue;
      const { set } = program.namespace(r.ns, inst);
      if (!set.has(r.value)) continue;
      const seen = used.get(set) ?? new Map();
      used.set(set, seen);
      const here = `${call.slot === "(opens)" ? "the opening" : `.${call.slot}`}, ${where(r.path)}`;
      const first = seen.get(r.value);
      if (!first) { seen.set(r.value, { where: here, line: call.loc.start.line }); continue; }
      report("B018", `${titled(inst)}${call.slot === "(opens)" ? "" : `, .${call.slot}`}: ${where(r.path)}: the ${r.ns} '${r.value}' is used a second time; its first use is in ${first.where} (line ${first.line})`, r.tip ?? `name each ${r.ns} once: remove one of the two uses, or declare another ${r.ns}`, { file: call.file, loc: call.loc });
    }
  }
  /** @type {Array<[string, Set<string>, any]>} */
  const scopes = [...program.names].map(([ns, set]) => [ns, set, null]);
  for (const inst of instances) for (const [ns, set] of program.scopedNames.get(inst) ?? []) scopes.push([ns, set, inst]);
  for (const [ns, set, owner] of scopes) {
    if (uses.get(ns) !== "once" || unsure.has(set)) continue;
    for (const value of set) {
      const d = program.declaredAt.get(set)?.get(value);
      if (used.get(set)?.has(value) || !d) continue;
      report("B019", `${titled(d.inst)}${d.slot ? `, .${d.slot}` : ""}: the ${ns} '${value}' is never used${owner ? ` in ${titled(owner)}` : ""}, and each ${ns} is used exactly once`, tips.get(ns) ?? `name '${value}' where ${an(ns)} is used once, or remove its declaration`, d.at);
    }
  }
}
