// The order of the checks: read the leg's files, judge each entry (lower it, run it against the original), then the
// passing entries together, then REPORT.md.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { readBench } from "./source.js";
import { lowerEntry, together, gpu } from "./lower.js";
import { differential } from "./differential.js";
import { readProposals } from "./proposals.js";
import { REPORT_SECTIONS, NEAR } from "./spec.js";
import { entries as lensEntries } from "../tasks/lens/signatures.js";
import { spec as lensSpec } from "../tasks/lens/spec.js";
import { entries as sceneEntries } from "../tasks/scene/signatures.js";
import { spec as sceneSpec } from "../tasks/scene/spec.js";
import { entries as groteskEntries } from "../tasks/grotesk/signatures.js";
import { spec as groteskSpec } from "../tasks/grotesk/spec.js";

/** @import { Task, Signature, TaskSpec, EntrySpec } from "./spec.js" */
/** @import { Unit, Problem } from "./source.js" */
/** @import { Found, Refusal } from "./lower.js" */
/** @import { Outcome } from "./differential.js" */
/** @import { Tier } from "./dialect.js" */

/** @type {Record<Task, { entries: Record<string, Signature>, spec: TaskSpec }>} */
export const TASK = { lens: { entries: lensEntries, spec: lensSpec }, scene: { entries: sceneEntries, spec: sceneSpec }, grotesk: { entries: groteskEntries, spec: groteskSpec } };

/** @typedef {"pass" | "wrong" | "near" | "trap" | "threw" | "apart" | "refused" | "missing" | "crash" | "open"} Status */

/**
 * One signature of one entry, judged.
 * @typedef {object} Judged
 * @property {Status} status
 * @property {Tier | null} tier  the tier it lowered in
 * @property {string[]} needs  the CPU tier's needs, each with its place
 * @property {Found[]} found  why it does not lower
 * @property {Found[]} bench  for a CPU-tier entry: why a Bench slot refuses it
 * @property {Outcome | null} outcome
 * @property {{ written: Refusal[] | string, f32: Refusal[] | string } | null} gpu  for a Bench entry
 * @property {string} [crash]
 */
/** @typedef {{ name: string, group: "first" | "further", declared: Judged, proposed: (Judged & { why: string, calls: string }) | null }} EntryResult */
/** @typedef {{ task: Task, problems: Problem[], entries: EntryResult[], together: Found[] | null, report: string | null }} LegResult */

/** @returns {Judged} */
const judged = (/** @type {Status} */ status) => ({ status, tier: null, needs: [], found: [], bench: [], outcome: null, gpu: null });

/**
 * @param {string} name @param {Signature} signature @param {EntrySpec} spec @param {Unit[]} units
 * @param {{ calls?: string, args?: (...a: any[]) => any[], result?: (r: any, ...a: any[]) => unknown, scale?: number }} o
 * @returns {Judged}
 */
function judge(name, signature, spec, units, o) {
  const calls = o.calls ?? name;
  if (!units.some((u) => u.name === calls && u.kind === "fn")) return judged("missing");
  try {
    const bench = lowerEntry(name, signature, units, "bench", { calls });
    const lowered = bench.ok ? bench : lowerEntry(name, signature, units, "cpu", { calls });
    if (!lowered.ok) return { ...judged("refused"), found: lowered.found };
    const tier = bench.ok ? "bench" : "cpu";
    const outcome = differential(name, spec, lowered, units, o);
    /** @type {Status} */
    const status = outcome.apart ? "apart" : outcome.threw ? "threw" : outcome.trapped ? "trap" : outcome.wrong ? (outcome.worst <= NEAR ? "near" : "wrong") : "pass";
    return { ...judged(status), tier, needs: lowered.needs, bench: bench.ok ? [] : bench.found, outcome, gpu: bench.ok ? gpu(name, signature, units, bench, calls) : null };
  } catch (e) {
    const err = /** @type {Error} */ (e);
    return { ...judged("crash"), crash: `${err.name}: ${err.message}\n${(err.stack ?? "").split("\n").slice(1, 4).join("\n")}` };
  }
}

/** @param {string} dir @returns {string | null} what REPORT.md lacks */
function reportProblem(dir) {
  const path = join(dir, "REPORT.md");
  if (!existsSync(path)) return "REPORT.md is missing";
  const lines = readFileSync(path, "utf8").split("\n");
  let from = 0;
  for (const section of REPORT_SECTIONS) {
    const at = lines.findIndex((l, i) => i >= from && /^#+ /.test(l) && l.toLowerCase().includes(section.toLowerCase()));
    if (at < 0) return `REPORT.md lacks the section "${section}", or has it out of order`;
    if (section === "Difficulty") {
      const end = lines.findIndex((l, i) => i > at && /^#+ /.test(l));
      if (!/\b[1-5]\b/.test(lines.slice(at, end < 0 ? undefined : end).join("\n"))) return "REPORT.md's Difficulty section gives no score from 1 to 5";
    }
    from = at + 1;
  }
  return null;
}

/**
 * @param {Task} task @param {string} dir
 * @param {{ only?: string[], scale?: number }} [o]  `only`: judge these entries alone; `scale`: the fraction of inputs
 * @returns {Promise<LegResult>}
 */
export async function checkLeg(task, dir, o = {}) {
  const { entries, spec } = TASK[task];
  const { units, problems } = readBench(dir);
  const read = await readProposals(dir, Object.keys(entries));
  problems.push(...read.problems);
  const names = Object.keys(entries).filter((n) => !o.only?.length || o.only.includes(n));
  /** @type {EntryResult[]} */
  const results = names.map((name) => {
    const declared = entries[name].params === null ? judged("open") : judge(name, entries[name], spec[name], units, { scale: o.scale });
    const p = declared.status === "pass" ? undefined : read.proposals[name];
    const proposed = p ? { ...judge(name, { ...entries[name], params: p.params, returns: p.returns }, spec[name], units, { calls: p.calls, args: p.args, result: p.result, scale: o.scale }), why: p.why, calls: p.calls ?? name } : null;
    return { name, group: entries[name].group, declared, proposed };
  });
  const passing = Object.fromEntries(results.flatMap((r) => (r.declared.status === "pass" ? [[r.name, { signature: entries[r.name], tier: /** @type {Tier} */ (r.declared.tier) }]] : [])));
  let joined = null;
  if (Object.keys(passing).length > 1) {
    try { joined = together(passing, units); } catch (e) { joined = [{ code: "-", message: `the kit threw: ${/** @type {Error} */ (e).message}`, tip: "", atEntry: true, where: "together" }]; }
  }
  return { task, problems, entries: results, together: joined, report: reportProblem(dir) };
}

