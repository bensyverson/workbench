// A part's port families in a run: what its step is handed and pushes into, by member. Inside the run a member is a
// port of its own, `<port>.<member>` (compiled.ports): it has its own queue, max and value. Only the runtime sees
// them grouped: `events.<port>.<member>` and `inputs.<port>.<member>`, one entry per member of the Program in force.

import { fillDefaults, valueProblem } from "../seam/index.js";
import { inputName } from "../workbench/members.js";

/** @import { Compiled } from "./compile.js" */

/** Whether an out or in port carries Events. @param {{ seam: { kind: string } }} port */
export const isEvent = (port) => port.seam.kind === "event";

/** The port a runtime declares a port's per-step max under: a member's is its family's. @param {{ name: string, of?: { port: string } }} port */
export const maxPort = (port) => port.of?.port ?? port.name;

/**
 * A flat map by port name, `<port>.<member>` for a member, as a runtime reads it: each family an object by member,
 * frozen, with one entry per member and none for a family with no member.
 * @template V @param {Compiled} compiled @param {Record<string, V>} flat  keyed by input port name
 * @returns {Record<string, any>}
 */
export function grouped(compiled, flat) {
  /** @type {Record<string, any>} */
  const out = Object.fromEntries(compiled.families.in.map((f) => [f, {}]));
  for (const [name, v] of Object.entries(flat)) {
    const of = compiled.ports.in[name]?.of;
    if (of) out[of.port][of.member] = v;
    else out[name] = v;
  }
  for (const f of compiled.families.in) Object.freeze(out[f]);
  return out;
}

/**
 * What a diagnostic about a port says as data: the port as `<side>.<port>` (a member's, its family) and, for a
 * member, its name.
 * @param {"in" | "out"} side @param {{ name: string, of?: { port: string, member: string } }} port
 * @returns {{ port: string, member?: string }}
 */
export const portData = (side, port) => (port.of ? { port: `${side}.${port.of.port}`, member: port.of.member } : { port: `${side}.${port.name}` });

/**
 * `portData` for an input member that is gone, from its name `<port>.<member>`; nothing for a name that is no
 * member's.
 * @param {Compiled} compiled @param {string} name
 */
export function memberData(compiled, name) {
  const family = compiled.families.in.find((f) => name.startsWith(`${f}.`));
  return family === undefined ? {} : { port: `in.${family}`, member: name.slice(family.length + 1) };
}

/**
 * The `to` members naming an input that no part of the run has: nothing holds their records to its seam, or fills
 * them (`filled`).
 * @param {Compiled} compiled
 */
export const unbacked = (compiled) => Object.values(compiled.ports.out).filter((o) => o.to && !o.seam.of);

/**
 * N019, the warning for one of them. @param {string} part @param {string} dialect @param {import("./compile.js").RunPort} o
 */
export function unbackedProblem(part, dialect, o) {
  const to = /** @type {import("../workbench/members.js").To} */ (o.to);
  const input = `${to.part}.in.${inputName(to)}`;
  return {
    ...portData("out", o), code: "N019",
    message: `part '${part}' (${dialect}): out.${o.name} names ${input}, and no part of the run has that input, so a record pushed into the member is not checked against its seam, nor filled with its defaults`,
    fix: `hand the Program named '${to.part}' to .part in a workbench and wire the member to it; a holder played alone has no such part, so check these records by playing the workbench file that has both`,
  };
}

/** A push to a name that is no member, as a diagnostic says it. @typedef {{ why: string, port: string, member: string, fix: string }} Stray */

/** The names a plain object answers that are no push. @param {string | symbol} k */
const passes = (k) => typeof k === "symbol" || k === "then" || k === "toJSON" || k in Object.prototype;

/**
 * A step's `ctx.events`: a list per Event output, a family's under `<port>.<member>`. A name that is no member is
 * refused where it is read or set, and remembered, so a runtime that catches the throw is still refused.
 * @param {Compiled} compiled
 * @returns {{ events: Record<string, any>, collect: () => Record<string, unknown[]>, stray: () => Stray | null }}
 *   `collect` gives the lists flat, by port name; `stray` says what was pushed to that is no member, or null
 */
export function stepEvents(compiled) {
  const outs = Object.values(compiled.ports.out).filter(isEvent);
  /** @type {Stray | null} */
  let stray = null;
  /** @type {Record<string, any>} */
  const events = Object.fromEntries(outs.filter((o) => !o.of).map((o) => [o.name, []]));
  /** @type {Record<string, string[]>} */
  const members = Object.fromEntries(compiled.families.out.map((f) => [f, outs.filter((o) => o.of?.port === f).map((o) => /** @type {{ member: string }} */ (o.of).member)]));
  /** @param {string} family @param {string} name @returns {Stray} */
  const noMember = (family, name) => ({
    why: `events.${family} has no member '${name}' (${members[family].length ? `its members: ${members[family].join(", ")}` : "it has no member"})`,
    port: `out.${family}`, member: name,
    fix: members[family].length ? `push to a member of out.${family}: ${members[family].join(", ")}` : `out.${family} has no member in this Program: push nothing into it, or declare a member in the Program`,
  });
  for (const [family, names] of Object.entries(members)) {
    const refuse = (/** @type {string} */ name) => { stray ??= noMember(family, name); throw new Error(stray.why); };
    events[family] = new Proxy(Object.fromEntries(names.map((m) => [m, /** @type {unknown[]} */ ([])])), {
      get(t, k) { return Object.hasOwn(t, k) || passes(k) ? Reflect.get(t, k) : refuse(String(k)); },
      set(t, k, v) { return Object.hasOwn(t, k) ? Reflect.set(t, k, v) : refuse(String(k)); },
    });
  }
  return {
    events,
    collect() {
      /** @type {Record<string, unknown[]>} */
      const flat = {};
      for (const o of outs) {
        if (!o.of) { flat[o.name] = events[o.name]; continue; }
        // a family replaced with some of its members pushed nothing for the others
        flat[o.name] = events[o.of.port][o.of.member] ?? [];
      }
      // a family replaced whole by the step is held to its members too
      for (const family of compiled.families.out) for (const name of Object.keys(events[family] ?? {})) if (!members[family].includes(name)) stray ??= noMember(family, name);
      return flat;
    },
    stray: () => stray,
  };
}

/**
 * The records a step pushed into `to` members, each held to the seam of the input its member names and filled with
 * that input's defaults, which the sender's runtime cannot read: so a record leaves the member whole, whatever input a
 * wire takes it to. Or why one does not fit.
 * @param {Compiled} compiled @param {Record<string, unknown[]>} events  by port name
 * @returns {{ events: Record<string, unknown[]> } | { why: string, port: string, member?: string, fix: string }}
 */
export function filled(compiled, events) {
  const out = { ...events };
  for (const o of Object.values(compiled.ports.out)) {
    if (!o.to || !o.seam.of) continue;
    for (const record of events[o.name]) {
      const bad = valueProblem(o.seam.of, record);
      const input = `${o.to.part}.in.${inputName(o.to)}`;
      if (bad) return {
        why: `events.${o.name}: a record does not fit ${input}, the input the member names: ${bad}`,
        ...portData("out", o), fix: `push a record that fits ${input}, ${o.seamText}; a field with a default may be left out`,
      };
    }
    out[o.name] = events[o.name].map((record) => fillDefaults(o.seam.of, record));
  }
  return { events: out };
}
