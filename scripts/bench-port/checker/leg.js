// The order of the checks: read the leg's files, judge each entry (lower it, run it against the original), then the
// passing entries together, then REPORT.md.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { readBench } from "./source.js";
import { lowerEntry, together, gpu } from "./lower.js";
import { differential, emit, thrown } from "./differential.js";
import { timeEntry, probeLimit } from "./timing.js";
import { judgeProposals } from "./proposed.js";
import { REPORT_SECTIONS, NEAR } from "./spec.js";
import { entries as lensEntries } from "../tasks/lens/signatures.js";
import { spec as lensSpec } from "../tasks/lens/spec.js";
import { entries as sceneEntries } from "../tasks/scene/signatures.js";
import { spec as sceneSpec } from "../tasks/scene/spec.js";
import { entries as synthEntries } from "../tasks/synth/signatures.js";
import { spec as synthSpec } from "../tasks/synth/spec.js";
import { entries as groteskEntries } from "../tasks/grotesk/signatures.js";
import { spec as groteskSpec } from "../tasks/grotesk/spec.js";

/** @import { Task, Signature, OpenSignature, TaskSpec, EntrySpec } from "./spec.js" */
/** @import { Timing, Limit, Effort } from "./timing.js" */
/** @import { Unit, Problem } from "./source.js" */
/** @import { Found, Refusal } from "./lower.js" */
/** @import { Outcome } from "./differential.js" */
/** @import { Tier } from "./dialect.js" */

/** @type {Record<Task, { entries: Record<string, Signature | OpenSignature>, spec: TaskSpec }>} */
export const TASK = { lens: { entries: lensEntries, spec: lensSpec }, scene: { entries: sceneEntries, spec: sceneSpec }, synth: { entries: synthEntries, spec: synthSpec }, grotesk: { entries: groteskEntries, spec: groteskSpec } };

/** @typedef {"pass" | "wrong" | "near" | "trap" | "threw" | "apart" | "refused" | "invalid" | "missing" | "crash" | "open"} Status  `invalid`: the IR verifier refuses what lowered; `open`: no signature is declared */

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
 * @property {Timing | null} timing  for a passing entry, when timing is asked for
 * @property {Limit | null} limit  and the entry's real-size input, when it has one
 * @property {string} [crash]
 */
/** @typedef {{ name: string, group: "first" | "further", open: { why: string, note: string } | null, declared: Judged, proposed: (Judged & { why: string, calls: string }) | null }} EntryResult */
/** @typedef {{ task: Task, problems: Problem[], entries: EntryResult[], together: Found[] | null, report: string | null }} LegResult */

/** @returns {Judged} */
const judged = (/** @type {Status} */ status) => ({ status, tier: null, needs: [], found: [], bench: [], outcome: null, gpu: null, timing: null, limit: null });

/**
 * @param {string} name @param {Signature} signature @param {EntrySpec} spec @param {Unit[]} units
 * @param {{ calls?: string, args?: (...a: any[]) => any[], result?: (r: any, ...a: any[]) => unknown, scale?: number, timing?: boolean | Effort }} o
 * @returns {Judged}
 */
function judge(name, signature, spec, units, o) {
  const calls = o.calls ?? name;
  if (!units.some((u) => u.name === calls && u.kind === "fn")) return judged("missing");
  try {
    const bench = lowerEntry(name, signature, units, "bench", { calls });
    const lowered = bench.ok ? bench : lowerEntry(name, signature, units, "cpu", { calls });
    if (!lowered.ok) return { ...judged("refused"), found: lowered.found };
    const tier = /** @type {Tier} */ (bench.ok ? "bench" : "cpu");
    if (lowered.unverified.length) return { ...judged("invalid"), tier, found: lowered.unverified };
    const outcome = differential(name, spec, lowered, units, o);
    /** @type {Status} */
    const status = outcome.apart ? "apart" : outcome.threw ? "threw" : outcome.trapped ? "trap" : outcome.wrong ? (outcome.worst <= NEAR ? "near" : "wrong") : "pass";
    const result = { ...judged(status), tier, needs: lowered.needs, bench: bench.ok ? [] : bench.found, outcome, gpu: bench.ok ? gpu(name, signature, units, bench, calls) : null };
    if (status !== "pass" || !o.timing) return result;
    const js = emit(lowered);
    const how = { ...(o.timing === true ? {} : o.timing), args: o.args, tell: (/** @type {unknown} */ e) => thrown(e, units).text };
    return { ...result, timing: timeEntry(name, spec, js, how), limit: probeLimit(spec, js, { ...how, metered: tier === "cpu" }) };
  } catch (e) {
    const err = /** @type {Error} */ (e);
    return { ...judged("crash"), crash: `${err.name}: ${err.message}\n${(err.stack ?? "").split("\n").slice(1, 4).join("\n")}` };
  }
}

/**
 * An entry judged under a leg's proposal (in the thread of proposed.js).
 * @param {Task} task @param {string} name @param {import("./proposals.js").Proposal} p @param {Unit[]} units
 * @param {{ scale?: number, timing?: boolean | Effort }} how
 */
export function judgeProposal(task, name, p, units, how) {
  const { group, from, note } = TASK[task].entries[name];
  return { ...judge(name, { group, from, note, params: p.params, returns: p.returns }, TASK[task].spec[name], units, { ...how, calls: p.calls, args: p.args, result: p.result }), why: p.why, calls: p.calls ?? name };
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
 * @param {{ only?: string[], scale?: number, timing?: boolean | Effort }} [o]  `only`: judge these entries alone;
 *   `timing`: time each passing entry (checker/timing.js); `scale`: the fraction of inputs
 * @returns {Promise<LegResult>}
 */
export async function checkLeg(task, dir, o = {}) {
  const { entries, spec } = TASK[task];
  const { units, problems } = readBench(dir);
  const names = Object.keys(entries).filter((n) => !o.only?.length || o.only.includes(n));
  /** @type {EntryResult[]} */
  const results = names.map((name) => {
    const entry = entries[name];
    const declared = "open" in entry ? judged("open") : judge(name, entry, spec[name], units, { scale: o.scale, timing: o.timing });
    return { name, group: entry.group, open: "open" in entry ? { why: entry.open, note: entry.note } : null, declared, proposed: null };
  });
  // Every declared signature is judged before any of the leg's JavaScript (proposals.js) runs, and that runs apart.
  if (existsSync(join(dir, "proposals.js"))) {
    const asked = results.filter((r) => r.declared.status !== "pass").map((r) => r.name);
    const answer = await judgeProposals({ task, dir, names: asked, scale: o.scale, timing: o.timing });
    problems.push(...answer.problems);
    for (const r of results) r.proposed = answer.proposed[r.name] ?? null;
  }
  const passing = Object.fromEntries(results.flatMap((r) => (r.declared.status === "pass" ? [[r.name, { signature: /** @type {Signature} */ (entries[r.name]), tier: /** @type {Tier} */ (r.declared.tier) }]] : [])));
  let joined = null;
  if (Object.keys(passing).length > 1) {
    try { joined = together(passing, units); } catch (e) { joined = [{ code: "-", message: `the kit threw: ${/** @type {Error} */ (e).message}`, tip: "", atEntry: true, where: "together" }]; }
  }
  return { task, problems, entries: results, together: joined, report: reportProblem(dir) };
}

