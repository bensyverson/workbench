// What a run takes from outside onto a part's Event input that no wire feeds (the `in` input), and what it keeps of the
// Events a part pushes (taps). An unwired Event input gets a queue of its own, shaped as a wire's so delivery, intake,
// stopping, checkpoints and stats treat it as one; its records are already in the input's seam, so nothing converts.

import { fillDefaults, valueProblem } from "../seam/index.js";
import { RunError } from "./codes.js";
import { isEvent } from "./members.js";

/** @import { Part } from "./part.js" */
/** @import { Wire } from "./wires.js" */
/** @import { Entry } from "./log.js" */

/** The producer part of an outside queue: no part has this name. */
export const OUTSIDE = "$in";

/**
 * One queue per Event input of a stepping part that no wire feeds.
 * @param {Part[]} parts @param {Wire[]} wires  the composition's, whose indexes the new ones continue
 * @returns {Wire[]}
 */
export function outsideWires(parts, wires) {
  /** @type {Wire[]} */
  const out = [];
  for (const p of parts) {
    for (const i of Object.values(p.compiled.ports.in)) {
      if (!isEvent(i) || wires.some((w) => w.to.part === p.name && w.to.port === i.name)) continue;
      out.push(outsideWire(p, i, wires.length + out.length));
    }
  }
  return out;
}

/**
 * The queue of one Event input no wire feeds. A rebuild can add a member of an input family, so a run also makes one
 * when the first record for such a member arrives.
 * @param {Part} p @param {import("./compile.js").RunPort} i @param {number} index @returns {Wire}
 */
export function outsideWire(p, i, index) {
  const keepLast = i.delivery && typeof i.delivery === "object" ? i.delivery.keepLast ?? null : null;
  return { index, from: { part: OUTSIDE, port: i.name }, to: { part: p.name, port: i.name }, event: true, delay: false, fromPage: false, records: null, keyed: false, keepLast, overflow: null, convert: [], rename: {}, dropped: [], queue: [], drops: 0, stopDrops: 0, overflowDrops: 0, carried: 0, text: `in → ${p.name}.in.${i.name}` };
}

/**
 * Checks an `in` input before it is logged: the input is an Event input of the part that no wire feeds (N011), and the
 * value fits its seam (N012). A member of an input family the part lacks now is taken when `later` says a record that
 * can be in force at the input's stamp has it. Returns the entry with its own copy of the value, as given (the defaults are filled when
 * it is delivered). Throws a RunError, the run unchanged.
 * @param {Entry} e @param {Part} p @param {Set<string>} fed  the inputs a wire feeds, "<part>.<input>"
 * @param {(t: any) => string} at @param {(family: string, member: string) => boolean} later
 * @returns {Entry}
 */
export function checkedIn(e, p, fed, at, later) {
  const name = /** @type {string} */ (e.name);
  const ins = p.compiled.ports.in;
  const events = Object.values(ins).filter(isEvent).map((i) => i.name);
  let port = Object.hasOwn(ins, name) ? ins[name] : undefined;
  if (!port) {
    const dot = name.indexOf(".");
    const family = /** @type {Record<string, any>} */ (p.runtime.dialect.seams.families?.in ?? {})[name.slice(0, dot)];
    if (dot > 0 && family && later(name.slice(0, dot), name.slice(dot + 1))) port = { ...family, name };
  }
  const refuse = (/** @type {string} */ code, /** @type {string} */ why) => new RunError([{ code, part: p.name, message: `an in input at ${at(e.T)} to ${p.name}.in.${name}: ${why}, so it is not logged and the run is unchanged` }]);
  if (!port) throw refuse("N011", `the part has no Event input '${name}' (its Event inputs: ${events.join(", ") || "none"})`);
  if (!isEvent(port)) throw refuse("N011", `'${name}' is a value input, and an in input addresses an Event input (${events.join(", ") || "the part has none"})`);
  if (fed.has(`${p.name}.${name}`)) throw refuse("N011", "a wire feeds that input: two senders on one queue would interleave records that the wire's size was planned for one");
  const value = structuredClone(e.value);
  const bad = valueProblem(port.seam.of, value);
  if (bad) throw refuse("N012", `the value does not fit the input's seam: ${bad}`);
  return { ...e, value };
}

/** The record to deliver for a logged `in` input: its own copy, the defaults filled. @param {Part} p @param {string} name @param {unknown} value */
export const delivered = (p, name, value) => fillDefaults(p.compiled.ports.in[name].seam.of, value);

/**
 * The Event outputs a run keeps, by handle `<part>.out.<output>`: every record pushed, in order, with its instant.
 * @param {string[]} handles @param {Part[]} parts
 */
export function createTaps(handles, parts) {
  const events = parts.flatMap((p) => Object.values(p.compiled.ports.out).filter(isEvent).map((o) => `${p.name}.out.${o.name}`));
  for (const h of handles) if (!events.includes(h)) throw new Error(`tap '${h}' is not an Event output of a part: the Event outputs are ${events.join(", ") || "none"}`);
  /** @type {Map<string, Array<{ T: number, record: unknown }>>} */
  const log = new Map(handles.map((h) => [h, []]));
  return {
    /** @param {string} part @param {string} port @param {number} T @param {unknown[]} records @param {(v: unknown) => unknown} freeze */
    push(part, port, T, records, freeze) { const l = log.get(`${part}.out.${port}`); if (l) for (const r of records) l.push({ T, record: freeze(structuredClone(r)) }); },
    /** @param {string} handle */
    read(handle) {
      const l = log.get(handle);
      if (!l) throw new Error(`run.tapped: '${handle}' is not tapped (pass it in createRun's taps): the tapped outputs are ${[...log.keys()].join(", ") || "none"}`);
      return [...l];
    },
    save: () => new Map([...log].map(([h, l]) => [h, l.length])),
    /** @param {Map<string, number>} lens */
    restore(lens) { for (const [h, l] of log) l.length = lens.get(h) ?? 0; },
  };
}
