// A lowered entry run on many inputs, in the reference interpreter and in the emitted JavaScript, against the original
// JavaScript function. The two backends must agree exactly; the original within TOLERANCE.
import { run } from "../../../kit/interp/index.js";
import { emitKernel, emitHelpers, instantiate } from "../../../kit/emit/js/index.js";
import { GLOBALS } from "./dialect.js";
import { random } from "./random.js";
import { seed } from "./seed.js";
import { TOLERANCE, GIVE_UP } from "./spec.js";
import { placeOf } from "./source.js";

/** @import { Lowering } from "./lower.js" */
/** @import { EntrySpec } from "./spec.js" */
/** @import { Unit } from "./source.js" */

/**
 * The first difference of `got` from `want`, or null. An absent field, undefined and null are one empty value.
 * `seen.most` keeps the largest relative difference met, passing or not.
 * @param {unknown} got @param {unknown} want @param {number} tolerance @param {{ most: number }} seen @param {string} [path]
 * @returns {{ path: string, got: unknown, want: unknown, by: number } | null}
 */
export function difference(got, want, tolerance, seen, path = "result") {
  const here = (by = Infinity) => ({ path, got, want, by });
  if (got === null || got === undefined || want === null || want === undefined) return (got ?? null) === (want ?? null) ? null : here();
  if (typeof want === "number") {
    if (typeof got !== "number") return here();
    if (Object.is(got, want) || got === want || (Number.isNaN(got) && Number.isNaN(want))) return null;
    if (!Number.isFinite(got) || !Number.isFinite(want)) return here();
    const by = Math.abs(got - want) / Math.max(1, Math.abs(want));
    seen.most = Math.max(seen.most, by);
    return by <= tolerance ? null : here(by);
  }
  if (typeof want !== "object") return got === want ? null : here();
  if (typeof got !== "object" || Array.isArray(got) !== Array.isArray(want)) return here();
  if (Array.isArray(want)) {
    const g = /** @type {unknown[]} */ (got);
    if (g.length !== want.length) return { path: `${path}.length`, got: g.length, want: want.length, by: Infinity };
    for (let i = 0; i < want.length; i++) { const d = difference(g[i], want[i], tolerance, seen, `${path}[${i}]`); if (d) return d; }
    return null;
  }
  for (const k of new Set([...Object.keys(want), ...Object.keys(got)])) {
    const d = difference(/** @type {any} */ (got)[k], /** @type {any} */ (want)[k], tolerance, seen, `${path}.${k}`);
    if (d) return d;
  }
  return null;
}

/** @param {unknown} v */
export function brief(v) {
  const t = JSON.stringify(v, (_k, x) => (typeof x === "number" && !Number.isFinite(x) ? String(x) : x)) ?? "undefined";
  return t.length > 600 ? `${t.slice(0, 600)}… (${t.length} characters)` : t;
}

/** The entry's emitted JavaScript, its helpers in scope. @param {Lowering} lowered @returns {(...a: any[]) => unknown} */
export function emit(lowered) {
  const emitted = emitKernel(/** @type {import("../../../kit/ir/ir.js").Kernel} */ (lowered.kernel));
  const scope = emitHelpers(Object.values(lowered.helpers).map((k) => emitKernel(k)));
  return instantiate(emitted, scope);
}

/** A thrown error in words, a trap's with the leg's line. @param {unknown} e @param {Unit[]} units */
export function thrown(e, units) {
  const err = /** @type {Error & { trap?: { kind: string, kernel: string, line: number, span: [number, number] } }} */ (e);
  if (!err.trap) return { trap: false, text: `threw ${err.name}: ${err.message}` };
  const unit = units.find((u) => u.name === err.trap?.kernel);
  const p = unit ? placeOf(unit, err.trap.span[0]) : null;
  return { trap: true, text: `trap ${err.trap.kind}: ${err.message}${p ? ` (${p.file}:${p.line})` : ""}` };
}

/**
 * @typedef {object} Outcome
 * @property {number} cases  inputs run in the emitted JavaScript
 * @property {number} interpreted  of those, also run in the interpreter
 * @property {number} agreed  inputs whose result matched the original
 * @property {number} wrong
 * @property {number} trapped
 * @property {number} threw
 * @property {number} apart  inputs on which the two backends disagreed
 * @property {number} most  the largest relative difference from the original
 * @property {number} worst  the largest relative difference among the wrong ones (Infinity: not a number's difference)
 * @property {number} steps  the most budget steps one interpreted call counted (CPU tier)
 * @property {number} cells  the most list items one interpreted call made
 * @property {number} ms  time in the interpreter
 * @property {string[]} first  the first failure of each kind, to read
 */

/**
 * @param {string} name @param {EntrySpec} entry @param {Lowering} lowered @param {Unit[]} units
 * @param {{ scale?: number, args?: (...a: any[]) => any[], result?: (r: any, ...a: any[]) => unknown }} [o]  `scale`: the
 *   fraction of the cases to run; `args` and `result`: a proposal's adapters between the declared shapes and its own
 * @returns {Outcome}
 */
export function differential(name, entry, lowered, units, o = {}) {
  const scale = o.scale ?? 1;
  const n = Math.max(1, Math.ceil(entry.n * scale));
  const interpN = Math.max(1, Math.ceil((entry.interp ?? entry.n) * scale));
  /** @type {Outcome} */
  const out = { cases: 0, interpreted: 0, agreed: 0, wrong: 0, trapped: 0, threw: 0, apart: 0, most: 0, worst: 0, steps: 0, cells: 0, ms: 0, first: [] };
  const kernel = /** @type {import("../../../kit/ir/ir.js").Kernel} */ (lowered.kernel);
  const js = emit(lowered);
  const told = new Set();
  const tell = (/** @type {string} */ kind, /** @type {() => string} */ text) => { if (!told.has(kind)) { told.add(kind); out.first.push(text()); } };
  /** @param {() => unknown} f @returns {{ value: unknown } | { failed: { trap: boolean, text: string } }} */
  const attempt = (f) => { try { return { value: f() }; } catch (e) { return { failed: thrown(e, units) }; } };
  let interpreting = true;
  const r = random(seed(name));
  for (let i = 0; i < n && out.trapped + out.threw < GIVE_UP; i++) {
    const original = entry.cases(r, i);
    const want = entry.oracle(...structuredClone(original));
    const made = attempt(() => (o.args ? o.args(...structuredClone(original)) : structuredClone(original)));
    if ("failed" in made) { out.threw++; tell("args", () => `the proposal's args adapter ${made.failed.text}`); continue; }
    const args = /** @type {unknown[]} */ (made.value);
    out.cases++;
    const a = attempt(() => js(...structuredClone(args)));
    if (interpreting && i < interpN) {
      const meter = { steps: 0, cells: 0 };
      const before = performance.now();
      const b = attempt(() => run(kernel, structuredClone(args), { helpers: lowered.helpers, globals: GLOBALS, meter }));
      out.ms += performance.now() - before;
      out.interpreted++;
      out.steps = Math.max(out.steps, meter.steps);
      out.cells = Math.max(out.cells, meter.cells);
      const same = "value" in a && "value" in b ? difference(a.value, b.value, 0, { most: 0 }) === null : "failed" in a && "failed" in b && a.failed.trap === b.failed.trap;
      if (!same) { out.apart++; tell("apart", () => `the backends disagree on ${brief(args)}: emitted ${"value" in a ? brief(a.value) : a.failed.text}; interpreter ${"value" in b ? brief(b.value) : b.failed.text}`); }
      if ("failed" in b) interpreting = false; // a run into a budget is slow to repeat
    }
    if ("failed" in a) {
      if (a.failed.trap) out.trapped++; else out.threw++;
      tell(a.failed.trap ? "trap" : "threw", () => `${a.failed.text} on ${brief(args)}`);
      continue;
    }
    const shaped = attempt(() => (o.result ? o.result(a.value, ...structuredClone(original)) : a.value));
    if ("failed" in shaped) { out.threw++; tell("result", () => `the proposal's result adapter ${shaped.failed.text}`); continue; }
    const seen = { most: 0 };
    const d = difference(shaped.value, want, TOLERANCE, seen);
    out.most = Math.max(out.most, seen.most);
    if (!d) { out.agreed++; continue; }
    out.wrong++;
    out.worst = Math.max(out.worst, d.by);
    tell("wrong", () => `${d.path} is ${brief(d.got)}, the original's is ${brief(d.want)}, for the arguments ${brief(original)}`);
  }
  return out;
}
