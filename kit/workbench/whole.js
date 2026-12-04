// What is checked of the wires together: the required inputs (S113), the loops (S115, S117), and, from the parts'
// runtimes, the param wires that rebuild at a rate (S118), each reliable Event wire's queue (S116), a part that must
// tick under `.clock("none")` (S123) and a clock that cannot be read (S128).

import { undelayedLoops } from "./wires.js";
import { paramLoops, rateOf } from "./param-wires.js";
import { clockOf } from "../define/runtime.js";
import { queueProblems } from "./queues.js";
import { CLOCKS } from "./clock.js";
import { PAGE, pageRuntimeFor, sharesName } from "./page.js";
import { partSide, sideOfEnd } from "./parts.js";
import { zeroOf } from "../seam/index.js";

/** @import { Part } from "./parts.js" */
/** @import { Report } from "./report.js" */
/** @import { Wire } from "./wire-check.js" */

/**
 * @param {Map<string, Part>} parts @param {Set<string>} attempted  the inputs some call wires, `<part>.<input>`, however the wire fared
 * @param {Report} report @param {boolean} alone  the workbench is an example run alone (alone.js), where nothing could be wired
 */
export function requiredInputs(parts, attempted, report, alone) {
  for (const p of parts.values()) {
    for (const i of Object.values(p.ports.in)) {
      if (!i.required || attempted.has(`${p.name}.${i.name}`)) continue;
      const missing = `the required input ${p.name}.in.${i.name} (${i.seamText}) has no wire`;
      const wire = `wire one: .wire(<part>.out.<port>, ${p.name}.in.${i.name})`;
      const sides = { to: { ...partSide(p), port: `in.${i.name}`, seam: i.seamText } };
      const zero = alone ? zeroOf(i.seam) : undefined;
      if (zero !== undefined) report.warn(p.at, "S113", `${missing}: an example runs alone, so it reads ${JSON.stringify(zero)}, its seam type's zero`, `in a workbench file ${wire}; if the example should show another value alone, give the input a default instead of required: true`, sides);
      else if (alone) report.error(p.at, "S113", `${missing}, and an example run alone can give it none: its seam type has no zero (an enum has none, nor a record with an enum field that has no default)`, `give the input a default instead of required: true, or play the Program in a workbench file and ${wire}`, sides);
      else report.error(p.at, "S113", missing, wire, sides);
    }
  }
}

/** @param {Map<string, Part>} parts @param {Wire[]} wires  in the order they were made @param {Report} report */
export function loops(parts, wires, report) {
  // a cycle of wires needs one delayed wire in it; which call comes last never decides it
  const order = [...parts.keys()];
  if (wires.some((w) => w.from.part.name === PAGE)) order.unshift(PAGE);
  const keyed = (/** @type {Wire} */ w) => ({ from: w.from.part.name, to: w.to.part.name, wire: w, key: `${w.from.text} ${w.to.text}` });
  // a declared output's value is the record's, so a wire from one waits on no step of its producer
  const isDeclared = (/** @type {Wire} */ w) => w.from.part.ports.out[w.from.name].declared === true;
  for (const { loop, hops } of undelayedLoops(order, wires.filter((w) => w.into === "in").map((w) => ({ ...keyed(w), delay: w.delay || isDeclared(w) })))) {
    const first = hops[0][0];
    /** @param {Wire[]} hop */
    const calls = (hop) => hop.map((w) => `.wire(${w.from.text}, ${w.to.text}, { delay: true })`).join(" and ");
    // delaying one of several parallel wires leaves the loop, so a fix delays all the wires of one hop
    report.error(first.at, "S115", `the wires make a loop with no delay: ${loop.join(" → ")} (${hops.flat().map((w) => `${w.from.text} → ${w.to.text}`).join(", ")}); each part would wait on the other within one instant`, `mark every wire of one hop of the loop delayed, so its consumer reads the previous instant's snapshot: ${hops.map((hop, i) => `${loop[i]} → ${loop[i + 1]}: ${calls(hop)}`).join("; or ")}`, { from: sideOfEnd(first.from), to: sideOfEnd(first.to) });
  }
  // a param wire applies between instants, so a loop through a stepping part is no cycle; one of param wires alone is
  for (const { loop, wires: ring } of paramLoops(order, wires.filter((w) => w.into === "param").map(keyed))) {
    const first = ring[0];
    for (const w of ring) w.ok = false;
    const how = loop[0] === loop[1] ? `${first.from.text} feeds ${first.to.text}, a param of its own part` : `the param wires make a loop: ${loop.join(" → ")} (${ring.map((w) => `${w.from.text} → ${w.to.text}`).join(", ")})`;
    report.error(first.at, "S117", `${how}; a rebuild runs init, which can change the output that sets the param again, with no step between`, "set the param from another part's output, or wire the output to an input the part reads each step", { from: sideOfEnd(first.from), to: sideOfEnd(first.to) });
  }
}

/**
 * The checks that need the parts' runtimes.
 * @param {Map<string, Part>} parts @param {Wire[]} wires @param {Record<string, any>} controls  the page's @param {boolean} still  the workbench says `.clock("none")`
 * @param {Report} report
 */
export function timing(parts, wires, controls, still, report) {
  // no run can be made of such a record (kit/run reads each clock the same way), and the checks below skip the part
  for (const p of parts.values()) {
    const c = p.runtime ? clockOf(p.runtime, p.record) : null;
    if (c && !c.ok) report.error(p.at, "S128", `part '${p.name}' (${p.dialectName}): ${c.error}; no run of this workbench can be made`, `if the clock reads a value that '${p.name}' states (a param, $.<name>, or an argument), give it one that makes a clock; otherwise fix the ${p.dialectName} runtime so clock(record) returns { tick: <seconds> }, { frame: true } or { demand: true } for every record that builds`, { to: partSide(p) });
  }
  // a param wire from a part that steps at a rate can change at every step, and each change rebuilds
  for (const w of wires.filter((x) => x.ok && x.into === "param" && !x.from.part.ports.out[x.from.name].declared)) {
    const from = w.from.part;
    const rate = rateOf(from.runtime ?? undefined, from.record, from.name);
    if (rate) report.warn(w.at, "S118", `${w.from.text} → ${w.to.text}: ${rate}, so ${w.from.text} may change at every step, and each change sets ${w.to.part.name}.$.${w.to.name} and rebuilds ${w.to.part.name} when build-time code reads it`, `if the value changes rarely (a level, a mode), ignore this; if it changes often, wire it to an input of ${w.to.part.name}, which reads it each step`, { from: sideOfEnd(w.from), to: sideOfEnd(w.to) });
  }
  queues(parts, wires, controls, report);
  // no clock means nothing moves time but an input, so a part that must tick would never step
  if (!still) return;
  for (const p of parts.values()) {
    const rate = rateOf(p.runtime ?? undefined, p.record, `part '${p.name}' (${p.dialectName})`);
    if (rate) report.error({ slot: "clock" }, "S123", `.clock("none"): ${rate}, and a run with no clock steps only when an input arrives, so it would never step on its own`, `declare .clock("display") (or drop the .clock call), so the run has frames to tick on; or, when the ${p.dialectName} package has nothing to animate, give its runtime clock: () => ({ demand: true })`, { to: partSide(p) });
  }
}

/** Each reliable Event wire's queue, sized from the clocks and per-step maxes (S116). @param {Map<string, Part>} parts @param {Wire[]} wires @param {Record<string, any>} controls @param {Report} report */
function queues(parts, wires, controls, report) {
  const live = wires.filter((w) => w.ok && w.into === "in");
  const timed = [...parts.values()].filter((p) => p.runtime);
  const sized = timed.map((p) => ({ name: p.name, dialect: p.dialectName, record: p.record }));
  if (live.some((w) => w.from.part.name === PAGE)) sized.push({ name: PAGE, dialect: PAGE, record: {} });
  const ends = live.map((w) => ({ from: { part: w.from.part.name, name: w.from.name, max: w.from.of?.port }, to: { part: w.to.part.name, name: w.to.name, max: w.to.of?.port }, delivery: w.to.part.ports.in[w.to.name].delivery }));
  const runtimes = [...timed.map((p) => /** @type {import("../define/runtime.js").Runtime} */ (p.runtime)), pageRuntimeFor(controls)];
  for (const pr of queueProblems(sized, ends, runtimes)) {
    const w = live[pr.wire];
    const sides = { from: sideOfEnd(w.from), to: sideOfEnd(w.to) };
    const onPage = w.from.part.name === PAGE;
    // a person is the one sender no party controls, so a page wire past its size folds rather than stops its consumer
    // (Ben, 2026-11-26): the author is told, as with a policy, and the build goes on
    if (!w.overflow && onPage) {
      const delta = controls[w.from.name]?.records === "delta";
      const how = delta
        ? `carries over what a step cannot take: the step takes the first ${pr.max} in order and the rest wait for the next, each with its own $T (a ${controls[w.from.name]?.kind} Control's records are never dropped), counted in the run's stats().carried`
        : `folds: ${pr.max === 1 ? "a step takes only the latest of what is waiting" : `a step takes the first ${pr.max - 1} in order, then the latest`} (the Control's state now), counted in the run's stats().overflow`;
      const tip = delta ? `if latency matters, ${pr.fix}; nothing is lost either way` : `if every change matters, ${pr.fix}; if only the latest state matters, ignore this`;
      const own = w.auto && !sharesName(controls, w.to.part.name, controls[w.from.name].control) ? `. No call writes this wire; to give it options, write it: .wire(page.out[${JSON.stringify(w.from.name)}], ${w.to.text}, { overflow: "<keepLast | keepFirst>" })` : "";
      report.warn(w.at, "S116", `${pr.message}; a page wire past its size ${how}`, `${tip}${own}`, sides);
      continue;
    }
    if (!w.overflow) { report.error(w.at, "S116", pr.message, `${pr.fix}; or, on this wire, { overflow: "keepLast" } (the newest ${pr.max} at each step) or { overflow: "keepFirst" } (the first ${pr.max})`, sides); continue; }
    const kept = w.overflow === "keepLast" ? `the newest ${pr.max}` : `the first ${pr.max}`;
    report.warn(w.at, "S116", `${pr.message}; the wire's { overflow: "${w.overflow}" } keeps ${kept} at each step and drops the rest, counted in the run's stats().overflow${onPage ? "; on a page wire it replaces the page wire's fold, so the latest held state may not arrive (a button can stay down)" : ""}`, `if every record matters, ${pr.fix}, and remove overflow; if dropping is intended, ignore this`, sides);
  }
}

/** @param {unknown} clock  the record's `.clock`, if any */
export const isStill = (clock) => clock === CLOCKS.none;

/**
 * Whether every part's runtime clock reads `{ demand: true }`, so nothing in the workbench moves on its own: what lets
 * an example run alone (alone.js), which has no `.clock` call to write, play as clock "none". False for no part, a part
 * with no runtime, a clock that does not read (S128) or a tick or frame part.
 * @param {Map<string, Part>} parts
 */
export function demandOnly(parts) {
  const all = [...parts.values()];
  return all.length > 0 && all.every((p) => {
    const c = p.runtime ? clockOf(p.runtime, p.record) : null;
    return c !== null && c.ok && c.clock.kind === "demand";
  });
}
