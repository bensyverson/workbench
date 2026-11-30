// One part in a run: its build (record, compiled Kernels, clock, key, revision), its state and seeded stream, and
// what its init and step are handed. The checks a run makes of a step live here: N002 (a state that does not fit,
// or too many Events), N003 (a step that changed its input or kept memory, in development runs), N004 (a throw).

import { clockOf } from "../define/runtime.js";
import { canonical, stateHash } from "../build/index.js";
import { stateErrorMessage } from "../define/state.js";
import { seedRng, next } from "./rng.js";
import { stepEvents, filled, isEvent, maxPort, portData } from "./members.js";

/** @import { Runtime, Clock } from "../define/runtime.js" */
/** @import { Q } from "../define/rational.js" */
/** @import { Compiled } from "./compile.js" */
/** @import { RunDiagnostic } from "./codes.js" */
/** @import { RngState } from "./rng.js" */

/**
 * Why a part stops: its diagnostic's code and message, and the data beside them.
 * @typedef {{ code: string, message: string } & Pick<RunDiagnostic, "port" | "member" | "runtime" | "fix">} Problem
 */

/**
 * A part's live record in the scheduler. `state` is null when init failed; `snapT` the instant of its last commit
 * (null for init's state); `lastValues` the canonical value inputs it last read and `lastParams` its params as its
 * state was last committed (a demand part's wake test: a param input or a same-key rebuild changes `params` with no
 * commit), and `lastInputs` the value inputs it was committed under (defaults at an init or a restart): all three
 * a checkpoint copies, so a rewind can set the Kernel globals back (`restoreGlobals`).
 * @typedef {{ name: string, index: number, dialect: string, runtime: Runtime, record: Record<string, any>, compiled: Compiled, clock: Clock, key: string, revision: number, content: string | null, state: any, hash: string, snapT: Q | null, stopped: boolean, stoppedBy: { code: string, T: string | null } | null, rng: RngState, lastFrameT: Q | null, stepped: boolean, rebuilt: boolean, lastValues: string | null, lastInputs: Record<string, unknown> | null, lastParams: Record<string, unknown> | null, params: Record<string, unknown>, files: Readonly<Record<string, unknown>>, program?: string }} Part
 */

/** A part's own fields a checkpoint copies (everything that changes while it runs). */
export const PART_FIELDS = /** @type {const} */ (["record", "compiled", "clock", "key", "revision", "content", "state", "hash", "snapT", "stopped", "stoppedBy", "rng", "lastFrameT", "stepped", "rebuilt", "lastValues", "lastInputs", "lastParams", "params"]);

/** Freezes plain data all the way down, so a step that changes what it was handed throws (N003). @param {any} v */
export function deepFreeze(v) {
  if (v === null || typeof v !== "object" || Object.isFrozen(v)) return v;
  Object.freeze(v);
  for (const k of Object.keys(v)) deepFreeze(v[k]);
  return v;
}

/** @param {unknown} e */
const isFrozenWrite = (e) => e instanceof TypeError && /read[- ]only|not extensible|Cannot assign|Cannot add property|Cannot delete|Cannot define property|frozen/i.test(e.message);

/** @param {"init" | "step"} what */
const threwFix = (what) => `change ${what} where the message says it failed, so that it returns for whatever it can be handed`;

/** @param {unknown} e */
const why = (e) => /** @type {Error} */ (e)?.message ?? String(e);

/**
 * The params a part's Kernels read as `$`: each declared param's value, then the host's.
 * @param {Record<string, any>} record @param {Record<string, unknown>} [given]
 */
export function paramsOf(record, given = {}) {
  /** @type {Record<string, unknown>} */
  const out = {};
  for (const [n, d] of Object.entries(/** @type {Record<string, any>} */ (record.params ?? {}))) out[n] = d && typeof d === "object" && "value" in d ? d.value : d;
  return { ...out, ...given };
}

/** The name a part's Dialect reads its params by (`params.name`, `$` by default). @param {Part} p */
const paramsName = (p) => /** @type {string} */ (p.runtime.dialect.def?.params?.name ?? "$");

/**
 * The globals a part's Kernels read in one init or step: the params, by the Dialect's params name (fields names
 * them u), and the inputs object (the value inputs).
 * @param {Part} p @param {Record<string, unknown>} values @param {Record<string, unknown>} [params]  the params, if not the part's own
 */
function globalsFor(p, values, params = p.params) {
  /** @type {Record<string, unknown>} */
  const g = { [paramsName(p)]: Object.freeze({ ...params }) };
  const inputs = p.runtime.dialect.seams.inputs;
  // a lambda cannot read a family's input, so the inputs object holds none
  if (inputs) g[inputs.name] = Object.freeze(Object.fromEntries(Object.entries(values).filter(([n]) => !p.compiled.ports.in[n]?.of)));
  p.compiled.globals.current = g;
  return g;
}

/** Each compiled build's kernels with the part's own slots aliased, made once per build. @type {WeakMap<Compiled, Record<string, Function>>} */
const aliased = new WeakMap();

/**
 * The kernels a part's init and step are handed: every lambda by its full id (`level.control`, `pop.spawn`), the
 * part's own, its root instance's, by slot name too (`control`), and a named call's by `<instance>.<slot>.<name>`
 * (ruling 1, 2026-11-26). A full id holds a dot, so a slot name never meets one; the aliases are not enumerable, so
 * the keys stay the ids.
 * @param {Part} p
 */
export function kernelsFor(p) {
  const hit = aliased.get(p.compiled);
  if (hit) return hit;
  /** @type {Record<string, Function>} */
  const out = { ...p.compiled.kernels };
  // a lambda's id is by its Program's name, which a part run alone may not be named by
  const own = `${p.program ?? p.name}.`;
  for (const [id, k] of Object.entries(p.compiled.kernels)) {
    if (id.startsWith(own) && !id.slice(own.length).includes(".")) Object.defineProperty(out, id.slice(own.length), { value: k, enumerable: false });
  }
  for (const [alias, id] of Object.entries(p.compiled.aliases)) if (!Object.hasOwn(out, alias)) Object.defineProperty(out, alias, { value: p.compiled.kernels[id], enumerable: false });
  Object.freeze(out);
  aliased.set(p.compiled, out);
  return out;
}

/**
 * The value inputs a part gets when nothing is wired: each input's default, a family member's under `<port>.<member>`.
 * @param {{ compiled: Compiled }} p
 */
export function defaults(p) {
  /** @type {Record<string, unknown>} */
  const out = {};
  for (const i of Object.values(p.compiled.ports.in)) if (!isEvent(i)) out[i.name] = i.default ?? null;
  return out;
}

/**
 * A state checked against its part's Program's state (the Dialect's, with the fields the Program declares): N003 when
 * it keeps a field the Program does not declare in the extensible struct (memory outside its state), N002 when it
 * does not fit otherwise, or null.
 * @param {Part} p @param {unknown} s @param {string} what
 * @returns {Problem | null}
 */
function stateProblem(p, s, what) {
  const bad = p.runtime.dialect.checkState?.(s, p.record) ?? [];
  if (!bad.length) return null;
  const outside = bad.filter((/** @type {{ outside?: true }} */ m) => m.outside);
  if (outside.length) {
    const misfits = bad.filter((/** @type {{ outside?: true }} */ m) => !m.outside);
    const also = misfits.length ? `\n  and it does not fit otherwise: ${stateErrorMessage(p.dialect, misfits)}` : "";
    return { code: "N003", message: `part '${p.name}' (${p.dialect}): ${what} a state that kept memory outside its state: ${stateErrorMessage(p.dialect, outside)}${also}`, fix: "keep only fields the Dialect's state or the Program declares: declare the field there, or leave it out of the state you return" };
  }
  return { code: "N002", message: `part '${p.name}': ${what} a state that does not fit: ${stateErrorMessage(p.dialect, bad)}`, fix: "return a state that fits the Dialect's state, with the fields the Program declares, each of its type" };
}

/**
 * N015 when what stopped an init or step was a CPU-tier Kernel's trap (kit/ir's trap.js shape: a budget ran out, an
 * item store fell outside its list, a list overran a boundary), else null for N004.
 * @param {Part} p @param {"init" | "step"} what @param {unknown} e
 * @returns {Problem | null}
 */
function trapped(p, what, e) {
  const t = /** @type {{ trap?: { kind: string, kernel: string, line: number } } | null} */ (e && typeof e === "object" ? e : null)?.trap;
  if (!t || typeof t.kind !== "string") return null;
  return { code: "N015", message: `part '${p.name}' (${p.dialect}): the ${what} trapped: ${/** @type {Error} */ (e).message}`, fix: "change the Kernel at the line the message names: bound its loop or recursion, keep its index inside the list, or raise the list's max" };
}

/**
 * Runs a part's init on its record: the state, or an error message (N004 when it threw, N002 or N003 when it does
 * not fit).
 * @param {Part} p @param {boolean} dev
 * @returns {{ state: any } | Problem}
 */
export function runInit(p, dev) {
  const globals = globalsFor(p, defaults(p));
  const ctx = { part: p.name, revision: p.revision, record: p.record, kernels: kernelsFor(p), rng: () => next(p.rng), params: globals[paramsName(p)], globals, files: p.files };
  /** @type {any} */
  let s;
  /** @param {Problem} x @returns {Problem} */
  const inInit = (x) => ({ ...x, runtime: "init" });
  try { s = p.runtime.init(p.record, ctx); } catch (e) { return inInit(trapped(p, "init", e) ?? { code: "N004", message: `part '${p.name}' (${p.dialect}): init threw: ${why(e)}`, fix: threwFix("init") }); }
  const bad = stateProblem(p, s, "init returned");
  if (bad) return inInit(bad);
  const state = dev ? deepFreeze(s) : s;
  // what the runtime set on ctx.globals during the init does not outlive it
  globalsFor(p, defaults(p));
  return { state };
}

/**
 * Sets a part's Kernel globals to the value inputs and params its committed state was committed under: after a
 * rewind restores the state, so a value output's Library function reads what a run stopped at that instant reads. A
 * part with no state (its init failed) keeps what it has.
 * @param {Part} p
 */
export function restoreGlobals(p) {
  if (p.state === null) return;
  globalsFor(p, p.lastInputs ?? defaults(p), p.lastParams ?? p.params);
}

/**
 * One step of a part. Returns the new state and the Events it pushed, or the diagnostic that stops it.
 * `events` comes back flat, by port name, each `to` member's records filled (members.js).
 * @param {Part} p @param {{ T: number, dt: number, inputs: Record<string, unknown>, values: Record<string, unknown>, dev: boolean }} o
 * @returns {{ state: any, events: Record<string, unknown[]>, rng: RngState } | Problem}
 */
export function runStep(p, { T, dt, inputs, values, dev }) {
  const outs = Object.values(p.compiled.ports.out).filter(isEvent);
  /** What the last attempt pushed to that is no member, or null. @type {ReturnType<ReturnType<typeof stepEvents>["stray"]>} */
  let stray = null;
  const attempt = () => {
    /** @type {RngState} */
    const rng = [...p.rng];
    const globals = globalsFor(p, values);
    const pushed = stepEvents(p.compiled);
    const ctx = { part: p.name, revision: p.revision, record: p.record, T, dt, inputs, params: globals[paramsName(p)], kernels: kernelsFor(p), rng: () => next(rng), events: pushed.events, globals, files: p.files };
    try {
      const state = p.runtime.step(p.state, ctx);
      return { state, events: pushed.collect(), rng };
    } finally { stray = pushed.stray(); }
  };
  /** @param {Problem} x @returns {Problem} */
  const inStep = (x) => ({ ...x, runtime: "step" });
  /** @returns {Problem} */
  const noMember = () => {
    const { why, ...where } = /** @type {NonNullable<typeof stray>} */ (stray);
    return { code: "N018", message: `part '${p.name}' (${p.dialect}): ${why}`, ...where, runtime: "push" };
  };
  /** @type {{ state: any, events: Record<string, unknown[]>, rng: RngState }} */
  let r;
  try { r = attempt(); } catch (e) {
    if (stray !== null) return noMember();
    if (dev && isFrozenWrite(e)) return inStep({ code: "N003", message: `part '${p.name}' (${p.dialect}): step changed the state it was handed (${why(e)}); return a new state instead`, fix: "return a new state: change a copy, never what the step was handed" });
    return inStep(trapped(p, "step", e) ?? { code: "N004", message: `part '${p.name}' (${p.dialect}): step threw: ${why(e)}`, fix: threwFix("step") });
  }
  if (stray !== null) return noMember();
  for (const o of outs) {
    const max = p.runtime.events.out[maxPort(o)], got = r.events[o.name].length;
    if (got > max) return {
      code: "N002", message: `part '${p.name}': events.${o.name}: ${got} records, and the runtime declares at most ${max} per step${o.of ? " per member" : ""} (events: { out: { ${maxPort(o)}: … } })`,
      ...portData("out", o), runtime: "max", fix: `push at most ${max} a step${o.of ? " into each member" : ""}, or raise events.out.${maxPort(o)} in the runtime`,
    };
  }
  const bad = stateProblem(p, r.state, "step returned");
  if (bad) return inStep(bad);
  if (dev) {
    // the same step on the same state must give the same result: anything else kept memory outside its state
    /** @type {any} */
    let again;
    try { again = attempt(); } catch (e) { again = { state: `threw: ${why(e)}`, events: {} }; }
    if (stateHash(again.state) !== stateHash(r.state) || canonical(again.events) !== canonical(r.events)) {
      return { code: "N003", message: `part '${p.name}' (${p.dialect}): step kept memory outside its state: a second step on the same state and inputs gave another result (a module-level variable, Math.random or a clock?)`, runtime: "step", fix: "keep what a step remembers in the state, draw with ctx.rng, and read time from ctx.T" };
    }
    deepFreeze(r.state);
  }
  // what the runtime set on ctx.globals during the step does not outlive it
  globalsFor(p, values);
  const whole = filled(p.compiled, r.events);
  if ("why" in whole) {
    const { why: misfit, ...where } = whole;
    return { code: "N002", message: `part '${p.name}' (${p.dialect}): ${misfit}`, ...where, runtime: "push" };
  }
  return { ...r, events: whole.events };
}

/** A part whose package holds no data files. */
const NO_FILES = Object.freeze({});

/**
 * A package's data files as a runtime reads them (`ctx.files`, ruling 5 of the declared Controls draft): each file the
 * Dialect names under `files`, decoded (kit/package's `data`), by its name, frozen deeply.
 * @param {any} pkg  kit/package's loadPackage result, or null @returns {Readonly<Record<string, unknown>>}
 */
export function filesOf(pkg) {
  /** @param {unknown} v @returns {unknown} */
  const freeze = (v) => { if (v !== null && typeof v === "object" && !Object.isFrozen(v)) { for (const x of Object.values(v)) freeze(x); Object.freeze(v); } return v; };
  const out = Object.fromEntries(Object.values(/** @type {Record<string, any>} */ (pkg?.data ?? {})).map((d) => [d.from.slice(6), freeze(structuredClone(d.value ?? d.text))]));
  return Object.keys(out).length ? Object.freeze(out) : NO_FILES;
}

/**
 * A fresh part for the run: compiled, clocked, keyed, seeded. Init is the caller's.
 * @param {{ name: string, program?: string, index: number, dialect: string, runtime: Runtime, record: Record<string, any>, compiled: Compiled, key: string, content: string | null, seed: number, params?: Record<string, unknown>, files?: Readonly<Record<string, unknown>> }} o
 * @returns {Part | string}  the part, or why its clock does not read
 */
export function makePart(o) {
  const c = clockOf(o.runtime, o.record);
  if (!c.ok) return c.error;
  return {
    name: o.name, program: o.program, index: o.index, dialect: o.dialect, runtime: o.runtime, record: o.record, compiled: o.compiled, clock: c.clock,
    key: o.key, revision: 1, content: o.content, state: null, hash: stateHash(null), snapT: null, stopped: false, stoppedBy: null, rng: seedRng(o.seed, o.name),
    lastFrameT: null, stepped: false, rebuilt: false, lastValues: null, lastInputs: null, lastParams: null, params: paramsOf(o.record, o.params),
    files: o.files ?? NO_FILES,
  };
}
