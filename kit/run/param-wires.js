// The run's param wires (the seams draft's rulings, 2026-11-26, leaf x3iG6D): after each instant, each wire into a
// param reads its producer's output, and when the value differs from what the param holds, logs a param input
// stamped with that instant, marked with the wire (`wire: "<part>.out.<port>"`). The scheduler applies a wire's
// input stamped T right after the instant T, ahead of every later instant (R2), so its stamp is a function of the
// instant that made it alone. The log is the record of what was applied, so a run from a log does not log a wire's
// input twice: one the log already holds from that wire at that stamp is the one this would make.

import { misfit as declMisfit } from "../define/params.js";
import { qText } from "../define/rational.js";
import { canonical } from "../build/index.js";
import { ends } from "./wires.js";
import { paramsOf } from "./part.js";

/** @import { Q } from "../define/rational.js" */
/** @import { Composed } from "../workbench/types.js" */
/** @import { Part } from "./part.js" */
/** @import { Entry } from "./log.js" */
/** @import { RunDiagnostic } from "./codes.js" */

/** Whether a composed wire sets a param: its `to` is `<part>.param.<name>`. @param {{ to: string }} w */
export const intoParam = (w) => ends(w.to).side === "param";

/**
 * The run's param wires, and which params the outside or the log has set (a rebuild keeps their values over the
 * declared values of its record; the rest take the record's). `given` is the run's `options.params`.
 * @param {Composed} composed @param {Map<string, Part>} byName
 * @param {(d: Omit<RunDiagnostic, "severity"> & { severity?: "error" | "warning" }) => void} report
 * @param {Record<string, Record<string, unknown>>} [given]
 * @param {{ misfit?: (c: Part, e: Entry) => { code: string, why: string } | null, unbuilt?: (c: Part, e: Entry) => { code: string, why: string } | null }} [judge]
 *   the scheduler's own checks of a param input, asked of a wire's before it is logged. `misfit`: why the input cannot
 *   apply under the part's record (paramMisfit: a value that does not fit the declaration, N008; a build-time param in
 *   a run with no build, N010), or null. `unbuilt`: why the part does not build with it (paramBuild: N017), or null;
 *   it keeps the record it built for when the input applies
 */
export function createParamFeed(composed, byName, report, given = {}, judge = {}) {
  const { misfit = () => null, unbuilt = () => null } = judge;
  const wires = composed.wires.filter(intoParam).map((w) => ({ from: ends(w.from), to: ends(w.to), source: w.from, text: `${w.from} → ${w.to}` }));
  /** The last value each wire could not set (N008, N010 and N017 are noted once per value), by wire. @type {Map<number, string>} */
  const refused = new Map();
  /**
   * What each wire's last value that did not build was judged under, so a wire held at it does not call the host's
   * build at every instant, and one the part did not build with as it applied (`notApplied`) is not logged again. That
   * second use changes what the log holds, so the checkpoints keep it.
   * @type {Map<number, { value: string, params: Record<string, unknown>, record: Record<string, any>, no: { code: string, why: string } }>}
   */
  const failed = new Map();
  /** The params set by `given` or a param input applied so far, by part. @type {Map<string, Set<string>>} */
  const set = new Map(Object.entries(given).map(([part, v]) => [part, new Set(Object.keys(v))]));

  /**
   * After the instant `T`: the inputs each param wire adds, stamped `T`. `logged` is what the log holds at `T` not yet
   * applied (a run from a log: the wire's own input, or a host's input after it).
   * @param {Q} T @param {Entry[]} logged @param {(e: Entry) => void} insert
   */
  function feed(T, logged, insert) {
    // the parts a param or rebuild input stamped `T` still waits for, a wire's own made earlier in this pass included:
    // the log applies it first, so what a later input builds under is not what stands now. A wire's input the log
    // already holds counts only once the pass reaches its wire: a later wire's was not there when the live run judged
    // an earlier one, and counted from the start it would log a value the live run refused
    const waits = new Set(logged.filter((e) => !e.wire && (e.kind === "param" || e.kind === "rebuild")).map((e) => e.part));
    wires.forEach((w, i) => {
      const p = byName.get(w.from.part), c = byName.get(w.to.part);
      // a declared output is the record's, so a producer with no state still has it
      if (!p || !c || (p.state === null && !p.compiled.declared.has(w.from.port))) return;
      const mine = logged.filter((e) => e.kind === "param" && e.part === c.name && e.name === w.to.port);
      if (mine.some((e) => e.wire === w.source)) { waits.add(c.name); return; } // logged: a run from a log
      const value = p.compiled.outputs[w.from.port]?.(p.state, p.params);
      if (value === undefined) return;
      // what the param holds right after `T`: the last of those inputs, else its value now
      const last = mine.at(-1);
      if (canonical(value) === canonical(last ? last.value : c.params[w.to.port])) return;
      /** @type {Entry} */
      const e = { kind: "param", T, part: c.name, name: w.to.port, value: structuredClone(value), wire: w.source };
      // what the log would refuse an input for is never logged by the run itself: the wire says so, once per value
      const bad = misfit(c, e);
      if (bad) {
        if (refused.get(i) === canonical(value)) return;
        refused.set(i, canonical(value));
        report({ code: bad.code, message: `${w.text}: ${bad.why}, so the wire does not set it; ${c.name} keeps its build`, part: c.name, T: qText(T), revision: c.revision });
        return;
      }
      // built here when nothing logged at `T` stands between: a value the part does not build with is never logged
      // and one it did not build with is not built again while the part's params and record stand. Behind an input
      // of the part that waits, it is logged and built as it applies (`notApplied`)
      const was = failed.get(i);
      const no = was && was.value === canonical(value) && was.params === c.params && was.record === c.record ? was.no : waits.has(c.name) ? null : unbuilt(c, e);
      if (no) {
        failed.set(i, { value: canonical(value), params: c.params, record: c.record, no });
        if (refused.get(i) === canonical(value)) return;
        refused.set(i, canonical(value));
        report({ code: no.code, message: `${w.text}: ${no.why}, so the wire does not set it; ${c.name} keeps its build`, part: c.name, T: qText(T), revision: c.revision });
        return;
      }
      // what the wire last could not set is forgotten when this input is set (`noteSet`), not here: a record that
      // does not start as it applies is said once per value too
      insert(e);
      waits.add(c.name);
    });
  }

  return {
    feed,
    /** Whether the composition has any param wire. */
    get any() { return wires.length > 0; },
    /** Whether a wire sets a param of `part`. @param {string} part */
    sets: (part) => wires.some((w) => w.to.part === part),
    /** A param input set `part`'s param `name`; `e` is the input, a wire's own included. @param {string} part @param {string} name @param {Entry} [e] */
    noteSet(part, name, e) {
      const s = set.get(part) ?? new Set(); s.add(name); set.set(part, s);
      const i = e?.wire ? wires.findIndex((w) => w.source === e.wire && w.to.part === part && w.to.port === name) : -1;
      if (i >= 0) { failed.delete(i); refused.delete(i); }
    },
    /**
     * A part's params as `$` reads them after a rebuild to `record`: its declared values, then the values of the
     * params the outside or the log has set (the part's current ones) but those `dropped`, then `edit`, the values the
     * rebuild itself sets.
     * @param {Part} p @param {Record<string, any>} record @param {Record<string, unknown>} [edit] @param {string[]} [dropped]
     */
    after(p, record, edit = {}, dropped = []) {
      const kept = [...set.get(p.name) ?? []].filter((n) => !dropped.includes(n));
      return paramsOf(record, { ...Object.fromEntries(kept.map((n) => [n, p.params[n]])), ...edit });
    },
    /**
     * The set params whose values an edited text's `record` does not take: the part's record declares the param and
     * `record` no longer does, or `record`'s declaration does not take the value (its type, range or options).
     * @param {Part} p @param {Record<string, any>} record @returns {string[]}
     */
    untaken: (p, record) => [...set.get(p.name) ?? []].filter((n) => {
      const decl = record.params?.[n];
      if (decl === undefined) return Object.hasOwn(p.record.params ?? {}, n);
      return decl !== null && typeof decl === "object" && !!declMisfit(p.params[n], decl);
    }),
    /** `names` of `part` are no longer set: each takes later records' declared values. @param {string} part @param {string[]} names */
    unset(part, names) { for (const n of names) set.get(part)?.delete(n); },
    /**
     * A param input the part `c` did not build with as it applied (its build refused the value, or gave a record the
     * run could not put in force): `no` is why. When a wire made it, the wire does not log that value again while the
     * part's params and record stand. Returns whether the wire has already said so for this value (noted once per
     * value); false for an input no wire made.
     * @param {Entry} e @param {Part} c @param {{ code: string, why: string }} no
     */
    notApplied(e, c, no) {
      const i = e.wire ? wires.findIndex((w) => w.source === e.wire && w.to.part === c.name && w.to.port === e.name) : -1;
      if (i < 0) return false;
      const value = canonical(e.value);
      failed.set(i, { value, params: c.params, record: c.record, no });
      const said = refused.get(i) === value;
      refused.set(i, value);
      return said;
    },
    save: () => ({ refused: [...refused], failed: [...failed], paramsSet: [...set].map(([k, v]) => [k, [...v]]) }),
    /** @param {{ refused: Array<[number, string]>, failed: Array<[number, { value: string, params: Record<string, unknown>, record: Record<string, any>, no: { code: string, why: string } }]>, paramsSet: Array<[string, string[]]> }} cp */
    restore(cp) {
      refused.clear(); for (const [k, v] of cp.refused) refused.set(k, v);
      failed.clear(); for (const [k, v] of cp.failed) failed.set(k, v);
      set.clear(); for (const [k, v] of cp.paramsSet) set.set(k, new Set(v));
    },
  };
}
