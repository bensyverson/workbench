// Port families: a port declared `each: "<ns>"` or `to: "<ns>"` has one member per name the Program declares, or per
// input of a held Program that it names with a handle. This says which members a Program has (from its builder's
// calls, or again from its record's, which lowering hands on), and what a holder's check says of a member handle.

import { TAG, tagged } from "./tags.js";
import { framesOf, SECONDS } from "../seam/index.js";
import { didYouMean } from "./codes.js";

/** @import * as T from "./define.js" */

const IDENT = /^[A-Za-z_$][\w$]*$/;

/**
 * One call as membership reads it: its construct, its argument specs, its arguments in their record forms and the
 * handles among them.
 * @typedef {{ construct: string, specs: unknown[], args: unknown[], handles: Array<{ of: string, part: string, side: string, name: string, member?: string, family?: boolean }> }} FamilyCall
 */

/** The name a `to` member goes by: the input it is for, `<part>.<input>`. @param {{ part: string, name: string, member?: string }} to */
export const toName = (to) => `${to.part}.${to.name}${to.member !== undefined ? `.${to.member}` : ""}`;

/** The argument specs of one of a construct's calls: its opening's, or a decl slot's. @param {Record<string, any>} def @param {string} slot @returns {unknown[]} */
export const specsOf = (def, slot) => (slot === "(opens)" ? def.opens ?? [] : def.slots?.[slot]?.kind === "decl" ? def.slots[slot].args : []);

/**
 * A family's members among these calls, in the calls' order, each once.
 * @param {T.Family} family @param {FamilyCall[]} calls
 * @returns {Map<string, T.FamilyMember>}
 */
export function membersOf(family, calls) {
  /** @type {Map<string, T.FamilyMember>} */
  const out = new Map();
  for (const call of calls) {
    if (family.family === "to") {
      for (const h of call.handles) {
        if (h.of !== family.of || h.side !== "in" || h.family) continue;
        const to = { part: h.part, side: /** @type {const} */ ("in"), name: h.name, ...(h.member !== undefined ? { member: h.member } : {}) };
        out.set(toName(to), { to });
      }
      continue;
    }
    call.specs.forEach((spec, i) => {
      const t = /** @type {any} */ (tagged(spec));
      const declares = (t?.[TAG] === "name" || t?.[TAG] === "program") && (typeof t.ns === "string" ? t.ns : call.construct) === family.of;
      const v = call.args[i];
      if (declares && typeof v === "string" && IDENT.test(v)) out.set(v, {});
    });
  }
  return out;
}

/** A builder's calls so far (grammar.js's Program). @param {any} program @returns {FamilyCall[]} */
export function programCalls(program) {
  return program.instances().flatMap((/** @type {any} */ inst) => [inst.openCall, ...inst.calls].filter(Boolean).map((/** @type {any} */ call) => ({ construct: inst.construct.name, specs: specsOf(inst.construct.def, call.slot), args: call.args, handles: call.found.handles })));
}

/**
 * Every family's members for one record's calls, as lowering hands them on.
 * @param {T.Seams["families"]} families @param {FamilyCall[]} calls
 * @returns {T.LoweredFamilies}
 */
export function lowerFamilies(families, calls) {
  const side = (/** @type {Record<string, T.Family>} */ of) => Object.fromEntries(Object.entries(of).map(([n, f]) => [n, Object.fromEntries(membersOf(f, calls))]));
  return { out: side(families.out), in: side(families.in) };
}

/**
 * What is wrong with a member handle of the Program `p`, or null: its family has no such member, or the handle was
 * taken before the Program declared it.
 * @param {{ part: string, side: string, name: string, member?: string, known?: boolean }} h
 * @param {T.Family} family @param {Map<string, T.FamilyMember>} members  as the Program has them finally
 * @returns {{ message: string, tip: string } | null}
 */
export function memberProblem(h, family, members) {
  const member = /** @type {string} */ (h.member);
  const port = `${h.part}.${h.side}.${h.name}`;
  const names = [...members.keys()];
  const from = family.family === "to" ? `name an input of a held ${family.of} with a handle in '${h.part}'` : `declare the ${family.of} in '${h.part}'`;
  if (!members.has(member)) {
    return {
      message: `${port} has no member '${member}'.${didYouMean(member, names)} ${names.length ? `It has: ${names.join(", ")}` : "It has no member yet"}`,
      tip: names.length ? `name one of: ${names.map((m) => `${port}.${m}`).join(", ")}` : `${from}, then take the member`,
    };
  }
  if (h.known) return null;
  return { message: `${port}.${member} was taken before '${h.part}' had that member`, tip: `${from} first, and take ${port}.${member} after that call` };
}

/**
 * A `to` member's seam is the seam of the input it names, taken whole, and a frame tag in it would name a frame the
 * sending Dialect does not declare: such an input is refused (B022) where it is named in a `to` namespace. The kit's
 * `s` is every package's.
 * @param {T.Dialect} holder @param {T.Dialect} held
 * @param {{ of: string, part: string, side: string, name: string, member?: string, family?: boolean }} h
 * @returns {{ message: string, tip: string } | null}
 */
export function frameProblem(holder, held, h) {
  if (h.side !== "in" || h.family) return null;
  const sends = Object.values(holder.seams.families.out).find((f) => f.family === "to" && f.of === h.of);
  if (!sends) return null;
  const input = h.member !== undefined ? held.seams.families.in[h.name] : held.seams.in[h.name];
  const frames = input?.seam ? [...framesOf(input.seam)].filter((f) => f !== SECONDS) : [];
  if (!frames.length) return null;
  const text = `${h.part}.${h.side}.${h.name}${h.member !== undefined ? `.${h.member}` : ""}`;
  return {
    message: `${text} is ${input.seamText}, tagged with the ${held.name} language's frame '${frames[0]}', and the ${holder.name} language's output '${sends.name}' would take that seam whole: sending to an input measured in a frame is not built`,
    tip: "name an input with no frame-tagged field, and report a need for this one",
  };
}
