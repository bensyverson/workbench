// One part's build for a run: its record lowered by its Grammar, every Runtime Lambda and helper compiled through
// the JS backend, and a reader for each value output. A Kernel reads the Dialect's globals (`$`, the inputs object,
// anything else the Dialect declares) by name; here each name is bound to a forwarding object that reads the part's
// current globals, which the scheduler sets before every init and step, so a Kernel compiled once sees each step's
// values. An Event input's record global (`record: { name, slots }`) is the exception: it is null when the runtime
// calls a Kernel without a record (ruling 6, 2026-11-26), so it is a variable in the Kernel's closure, set from the
// current globals as each call starts.

import { emitKernel, instantiate } from "../emit/js/index.js";
import { PAGE_GLOBALS } from "../define/page-globals.js";
import { familyPorts } from "../workbench/members.js";
import { zeroOf } from "../seam/index.js";

/** @import { Runtime } from "../define/runtime.js" */
/** @import { Emitted } from "../emit/js/emit.js" */

/**
 * A part compiled for one record. `kernels` by lambda id; `sources` their emitted text (what a build event compares);
 * `outputs` a reader per value output, `(state, params) => value`; `globals.current` what the
 * Kernels' global names read now; `aliases` each named call's `<instance>.<slot>.<name>` and the id it names;
 * `frames` each frame's extent and the Dialect's edges(record), for this record. `ports` is each side's ports for this
 * record, a port family's members each a port `<port>.<member>`; `families` the families' ports, with or without a
 * member; `declared` the outputs whose value is the record's, read with no state.
 * @typedef {{ ok: true, kernels: Record<string, (...args: any[]) => any>, sources: Record<string, string>, aliases: Record<string, string>, outputs: Record<string, (state: any, params: any) => unknown>, globals: { current: Record<string, unknown> }, frames: { extents: Record<string, import("../seam/frames.js").Box>, edges: Array<{ from: string, to: string, edge: import("../seam/frames.js").Edge }> }, ports: { out: Record<string, RunPort>, in: Record<string, RunPort> }, families: { out: string[], in: string[] }, declared: Set<string> }} Compiled
 */
/**
 * A port in a run: the Dialect's, or a family member's (`of`; `to` the input a `to` member names, whose seam it takes,
 * with no `seam.of` when no part of the run has that input).
 * @typedef {{ name: string, seam: any, of?: { port: string, member: string }, to?: import("../workbench/members.js").To, required?: boolean, default?: unknown, delivery?: any, [key: string]: any }} RunPort
 */

/**
 * Lowers and compiles a part, or gives the lowering's errors.
 * @param {Runtime} runtime @param {Record<string, any>} record
 * @param {(to: import("../workbench/members.js").To) => any} [namedPort]  the input a `to` member names, from the run's parts
 * @param {{ alone?: boolean }} [options]  `alone`: the composed record is an example run alone, where nothing can wire
 *   a required value input, so each takes its seam type's zero as its default
 * @returns {Compiled | { ok: false, diagnostics: unknown[] }}
 */
export function compilePart(runtime, record, namedPort = () => undefined, { alone = false } = {}) {
  const dialect = runtime.dialect;
  /** @type {any} */
  let low;
  try { low = runtime.grammar.lower(record); } catch (e) { return { ok: false, diagnostics: [{ code: "N004", message: `lowering threw: ${/** @type {Error} */ (e)?.message ?? String(e)}` }] }; }
  const errors = low.diagnostics.filter((/** @type {any} */ d) => d.severity === "error" || d.severity === undefined);
  if (errors.length) return { ok: false, diagnostics: errors };
  /** @type {Record<string, any>} */
  const intrinsics = {};
  for (const [n, i] of Object.entries(/** @type {Record<string, any>} */ (dialect.intrinsics))) if (i.js) intrinsics[n] = i;
  const globals = { current: /** @type {Record<string, unknown>} */ ({}) };
  const records = recordNames(dialect);
  const scope = globalScope(dialect, globals, records);
  /** @type {Emitted[]} */
  const helperEmits = low.helpers.filter((/** @type {any} */ h) => h.kind === "fn" && h.result?.kernel).map((/** @type {any} */ h) => emitKernel(h.result.kernel, { intrinsics }));
  const linked = helperEmits.length ? helpersWith(helperEmits, scope, records) : { fns: {}, sync: null };
  const helpers = linked.fns;
  /** @type {Compiled["kernels"]} */
  const kernels = {};
  /** @type {Record<string, string>} */
  const sources = {};
  /** @type {Record<string, string>} */
  const aliases = {};
  for (const l of low.lambdas) {
    if (!l.result.kernel) continue;
    if (l.alias) aliases[l.alias] = l.ref.id;
    const e = emitKernel(l.result.kernel, { intrinsics });
    kernels[l.ref.id] = records.length ? withRecords(e, { ...scope, ...helpers }, records, globals, linked.sync) : /** @type {any} */ (instantiate(e, { ...scope, ...helpers }));
    sources[l.ref.id] = [...e.prelude, e.source].join("\n");
  }
  /** @type {Compiled["outputs"]} */
  const outputs = {};
  /** @type {Set<string>} */
  const declared = new Set();
  for (const p of Object.values(/** @type {Record<string, any>} */ (dialect.seams.out))) {
    if (p.seam.kind === "event") continue;
    if (p.declared) { const v = low.seams?.declared?.[p.name]; declared.add(p.name); outputs[p.name] = () => structuredClone(v); continue; }
    if (typeof p.from === "string") { const path = p.from.split("."); outputs[p.name] = (s) => path.reduce((/** @type {any} */ v, /** @type {string} */ k) => v?.[k], s); continue; }
    const k = low.seams?.outputs?.[p.name]?.kernel;
    if (k) outputs[p.name] = /** @type {any} */ (instantiate(emitKernel(k, { intrinsics }), helpers));
  }
  // each frame's box and the Dialect's edges for this record, which the re-plan after a rebuild reads (replan.js)
  const frames = { extents: low.seams?.extents ?? {}, edges: low.seams?.edges ?? [] };
  const { ports, families } = portsOf(dialect, low.seams?.families, namedPort);
  return { ok: true, kernels, sources, aliases, outputs, globals, frames, declared, ports: alone ? { ...ports, in: zeroed(ports.in) } : ports, families };
}

/**
 * Each required value input with its seam type's zero as its default; one whose type has none keeps none.
 * @param {Record<string, RunPort>} ins @returns {Record<string, RunPort>}
 */
function zeroed(ins) {
  return Object.fromEntries(Object.entries(ins).map(([name, p]) => {
    const zero = p.required && p.seam.kind !== "event" ? zeroOf(p.seam) : undefined;
    return [name, zero === undefined ? p : { ...p, default: zero }];
  }));
}

/**
 * Each side's ports for one record: the Dialect's, then one per member of each family, as lowering counted them.
 * @param {any} dialect @param {any} members  lowering's `seams.families` @param {(to: import("../workbench/members.js").To) => any} namedPort
 * @returns {{ ports: Compiled["ports"], families: Compiled["families"] }}
 */
function portsOf(dialect, members, namedPort) {
  const families = dialect.seams.families ?? { out: {}, in: {} };
  const side = (/** @type {"out" | "in"} */ s) => {
    const of = familyPorts(families[s], members?.[s] ?? {}, namedPort);
    // a `to` member whose input no part of the run has is still an Event output: nothing is wired from it
    for (const p of Object.values(of)) p.seam ??= { kind: "event" };
    return { ...dialect.seams[s], ...of };
  };
  return { ports: { out: side("out"), in: side("in") }, families: { out: Object.keys(families.out), in: Object.keys(families.in) } };
}

/** The names an Event input's record is read by: null in a Kernel called without one. @param {any} dialect @returns {string[]} */
const recordNames = (dialect) => Object.values(/** @type {Record<string, any>} */ (dialect.seams.in)).flatMap((i) => (i.record ? [i.record.name] : []));

/**
 * Sets each record name in a closure from the current globals: the record, or null when the runtime set none.
 * @param {string[]} records @returns {string}
 */
const syncSource = (records) => `(g) => { ${records.map((n) => `${n} = g[${JSON.stringify(n)}] ?? null;`).join(" ")} }`;

/**
 * A Kernel whose closure holds the record names as variables, set as each call starts (and the helpers' too).
 * @param {Emitted} e @param {Record<string, unknown>} scope @param {string[]} records
 * @param {{ current: Record<string, unknown> }} globals @param {((g: Record<string, unknown>) => void) | null} helpersSync
 */
function withRecords(e, scope, records, globals, helpersSync) {
  const body = `"use strict";\n${e.prelude.map((p) => `${p}\n`).join("")}let ${records.join(", ")};\nreturn [(${e.source}), ${syncSource(records)}];`;
  const [k, sync] = new Function(...Object.keys(scope), body)(...Object.values(scope));
  return /** @type {(...args: any[]) => any} */ ((/** @type {any[]} */ ...args) => {
    sync(globals.current);
    helpersSync?.(globals.current);
    return k(...args);
  });
}

/**
 * The Dialect's globals as names a Kernel can read: each a forwarding object over `globals.current[name]`, but for
 * the record names, which each closure holds itself, and the page globals (kit/define's PAGE_GLOBALS: Math), which
 * are left to the page. Any other name is the run's, even one the host has too (a browser's `status`).
 * @param {any} dialect @param {{ current: Record<string, unknown> }} globals @param {string[]} records
 * @returns {Record<string, unknown>}
 */
function globalScope(dialect, globals, records) {
  const names = new Set(Object.keys(dialect.def.globals ?? {}));
  if (dialect.seams.inputs) names.add(dialect.seams.inputs.name);
  for (const n of records) names.delete(n);
  /** @type {Record<string, unknown>} */
  const scope = {};
  for (const n of names) {
    if (PAGE_GLOBALS.includes(n)) continue;
    const target = () => {
      const v = globals.current[n];
      if (v === null || typeof v !== "object") throw new TypeError(`the global '${n}' has no value in this step: the runtime sets ctx.globals.${n} before calling a Kernel that reads it`);
      return /** @type {object} */ (v);
    };
    scope[n] = new Proxy({}, {
      get: (_t, k) => Reflect.get(target(), k),
      set: (_t, k, v) => Reflect.set(target(), k, v),
      has: (_t, k) => Reflect.has(target(), k),
    });
  }
  return scope;
}

/**
 * A program's helpers, callable by name and able to call one another, with the globals in scope, and the record
 * names as variables of their closure (`sync` sets them; null when there are none).
 * @param {Emitted[]} helpers @param {Record<string, unknown>} scope @param {string[]} records
 * @returns {{ fns: Record<string, (...args: any[]) => unknown>, sync: ((g: Record<string, unknown>) => void) | null }}
 */
function helpersWith(helpers, scope, records) {
  const prelude = [...new Set(helpers.flatMap((h) => h.prelude))];
  const vars = records.length ? `let ${records.join(", ")};\n` : "";
  const body = `"use strict";\n${prelude.join("\n")}\n${vars}${helpers.map((h) => `const ${h.name} = (${h.source});`).join("\n")}\nreturn [{ ${helpers.map((h) => h.name).join(", ")} }, ${records.length ? syncSource(records) : "null"}];`;
  const [fns, sync] = new Function(...Object.keys(scope), body)(...Object.values(scope));
  return { fns, sync };
}
