// Lowering a leg's entries with the kit's own lowering (kit/lower, unchanged): one entry at a time, in a Bench slot
// and, failing that, a CPU-tier slot; then the entries that pass together, as one program would hold them; and what a
// GLSL target would refuse of a Bench entry.
import { lowerProgram } from "../../../kit/lower/index.js";
import { lowerToLir } from "../../../kit/lir/index.js";
import { verify } from "../../../kit/ir/index.js";
import { environment, wrapper } from "./dialect.js";
import { placeOfDiagnostic, placeOf, reachedBy } from "./source.js";

/** @import { Unit } from "./source.js" */
/** @import { Signature } from "./spec.js" */
/** @import { Tier, Num } from "./dialect.js" */
/** @import { Kernel } from "../../../kit/ir/ir.js" */

/** @typedef {{ code: string, message: string, tip: string, where: string, atEntry: boolean }} Found */
/** @typedef {{ ok: boolean, found: Found[], unverified: Found[], kernel: Kernel | null, helpers: Record<string, Kernel>, needs: string[] }} Lowering  `unverified`: what the IR verifier refuses of the Kernels that lowered */

/** @param {{ file: string, line: number, column: number }} p */
const where = (p) => `${p.file}:${p.line}:${p.column}`;

/**
 * Lowers the slots' lambdas with the units as the program's helpers and constants.
 * @param {Record<string, { signature: Signature, tier: Tier, calls?: string }>} entries
 * @param {Unit[]} units @param {Num} [num]
 */
function lowerTogether(entries, units, num = "f64") {
  const env = environment(entries, num);
  const names = Object.keys(entries);
  const r = lowerProgram(env, names.map((n) => wrapper(n, entries[n].signature, entries[n].calls)), units.map((u) => ({ name: u.name, kind: u.kind, src: u.src })));
  const byName = new Map(units.map((u) => [u.name, u]));
  /** @type {Found[]} */
  const found = [];
  names.forEach((n, i) => {
    const unit = byName.get(entries[n].calls ?? n);
    for (const d of r.results[i].diagnostics) {
      if (d.severity !== "error") continue;
      found.push({ code: d.code, message: d.message, tip: d.tip, atEntry: true, where: unit ? where(placeOf(unit, 0)) : n });
    }
  });
  for (const h of r.helpers) {
    for (const d of h.result.diagnostics) {
      if (d.severity === "error") found.push({ code: d.code, message: d.message, tip: d.tip, atEntry: false, where: where(placeOfDiagnostic(/** @type {Unit} */ (byName.get(h.name)), d)) });
    }
  }
  const ok = found.length === 0 && r.results.every((x) => x.ok) && r.helpers.every((h) => h.result.ok);
  if (!ok && !found.length) found.push({ code: "-", message: "the kit refused it and gave no diagnostic", tip: "report this: it is a kit bug", atEntry: true, where: names.join(", ") });
  return { r, ok, found, byName, unverified: ok ? unverified(r, names.map((n) => entries[n].calls ?? n), byName) : [] };
}

/**
 * The IR verifier's refusals of every Kernel that lowered: lowering is trusted only as far as it verifies (the test
 * suite switches the same check on inside lowering).
 * @param {ReturnType<typeof lowerProgram>} r @param {string[]} calls  the leg's function behind each entry
 * @param {Map<string, Unit>} byName
 * @returns {Found[]}
 */
export function unverified(r, calls, byName) {
  const kernels = [
    ...r.results.map((x, i) => ({ kernel: x.kernel, name: calls[i], atEntry: true })),
    ...r.helpers.flatMap((h) => (h.kind === "fn" ? [{ kernel: h.result.kernel, name: h.name, atEntry: false }] : [])),
  ];
  return kernels.flatMap(({ kernel, name, atEntry }) => (kernel ? verify(kernel, { tier: kernel.tier ?? "bench" }) : []).map((d) => {
    const unit = byName.get(name);
    return { code: d.code, message: `${name}: ${d.message}`, tip: "lowering made a Kernel the IR verifier refuses: report this, it is a kit bug", atEntry, where: unit ? where(placeOf(unit, !atEntry && d.span ? d.span[0] : 0)) : name };
  }));
}

/**
 * One entry in one tier.
 * @param {string} name @param {Signature} signature @param {Unit[]} units  the leg's units
 * @param {Tier} tier @param {{ calls?: string, num?: Num }} [o]
 * @returns {Lowering}
 */
export function lowerEntry(name, signature, units, tier, o = {}) {
  const reached = reachedBy(units, o.calls ?? name);
  const { r, ok, found, byName, unverified } = lowerTogether({ [name]: { signature, tier, calls: o.calls } }, reached, o.num);
  const helpers = Object.fromEntries(r.helpers.flatMap((h) => (h.kind === "fn" && h.result.kernel ? [[h.name, h.result.kernel]] : [])));
  // each unit's own needs (one it has through a callee is the callee's), at the leg's own line
  const needs = r.helpers.flatMap((h) => (h.result.needs ?? []).filter((n) => !n.via).map((n) => {
    const unit = /** @type {Unit} */ (byName.get(h.name));
    const p = placeOf(unit, n.span[0]);
    return `${n.need} (${h.name} ${n.what}, ${p.file}:${p.line})`;
  }));
  return { ok, found, unverified, kernel: ok ? r.results[0].kernel : null, helpers, needs };
}

/**
 * The entries that pass alone, lowered as the one program a package would be: each helper then has one signature for
 * all of them.
 * @param {Record<string, { signature: Signature, tier: Tier, calls?: string }>} entries @param {Unit[]} units
 * @returns {Found[]}
 */
export function together(entries, units) {
  const reached = new Set(Object.entries(entries).flatMap(([n, e]) => reachedBy(units, e.calls ?? n)));
  const both = lowerTogether(entries, units.filter((u) => reached.has(u)));
  return [...both.found, ...both.unverified];
}

/** @typedef {{ code: string, count: number, first: string }} Refusal */

// The harness declares no bare intrinsics, so a target has nothing to spell: kit/lir refuses a `Math.<fn>` call before it
// would ask (R002).
/** @param {Kernel} main @param {Record<string, Kernel>} helpers @returns {Refusal[]} */
function refusals(main, helpers) {
  const r = lowerToLir(/** @type {any} */ ({ name: main.name, main, helpers: Object.values(helpers), uniforms: {} }), /** @type {any} */ ({ spell: () => null }));
  /** @type {Map<string, Refusal>} */
  const by = new Map();
  for (const d of r.diagnostics) {
    const had = by.get(d.code);
    if (had) had.count++;
    else by.set(d.code, { code: d.code, count: 1, first: `${d.kernel}: ${d.message}` });
  }
  return [...by.values()];
}

/**
 * What a GLSL target would refuse of a Bench entry: as written, and with every f64 of its signature made an f32 (GLSL
 * has no f64, so as written the first refusal is nearly always that).
 * @param {string} name @param {Signature} signature @param {Unit[]} units @param {Lowering} bench @param {string} [calls]
 * @returns {{ written: Refusal[] | string, f32: Refusal[] | string }}
 */
export function gpu(name, signature, units, bench, calls) {
  const safely = (/** @type {() => Refusal[] | string} */ f) => { try { return f(); } catch (e) { return `kit/lir threw: ${/** @type {Error} */ (e).message}`; } };
  return {
    written: safely(() => refusals(/** @type {Kernel} */ (bench.kernel), bench.helpers)),
    f32: safely(() => {
      const l = lowerEntry(name, signature, units, "bench", { calls, num: "f32" });
      return l.ok ? refusals(/** @type {Kernel} */ (l.kernel), l.helpers) : `retyped to f32 it does not lower: ${l.found.slice(0, 3).map((d) => `${d.where} ${d.code} ${d.message}`).join("; ")}`;
    }),
  };
}
