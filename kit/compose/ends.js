// A port family's member as a composition's call gives it: the end it names (or why it names none), and what .wireEach
// and .leave say. The decisions of coverage are members.js's; this turns handles into the data it takes and its answer
// into diagnostics and wires. A handle is read only through handleInfo: a family answers any other name as a member.

import { isHandle, handleInfo } from "../define/handles.js";
import { memberProblem } from "../define/families.js";
import { coverage, inputName, portName } from "./members.js";

/** @import { Handle } from "../define/handles.js" */
/** @import { Part, End, Resolved, At } from "./analyze.js" */
/** @import { Side, GlueCall } from "./compose.js" */
/** @typedef {{ from?: Side, to?: Side }} Sides */
/**
 * What analyze.js gives: the parts and its diagnostics.
 * @typedef {{ parts: Map<object, Part>, broken: Set<Part>, add: (at: At, code: string, message: string, fix: string, sides?: Sides, severity?: "error" | "warning") => void, handleText: (h: any) => string }} MembersContext
 */

/** @param {MembersContext} ctx */
export function createMembers(ctx) {
  const { parts, broken, add, handleText } = ctx;

  /**
   * B004: a family where one port (or frame) is taken.
   * @param {Part} p @param {Handle} h  a family @param {At} at @param {string} call @param {Sides} sides
   */
  function family(p, h, at, call, sides) {
    const text = handleText(h);
    const names = Object.keys(p.members[/** @type {"out" | "in"} */ (h.side)][h.name] ?? {}).map((m) => `${text}.${m}`);
    const whole = p.seams.families[/** @type {"out" | "in"} */ (h.side)][h.name].family === "to" ? `, or wire them all: .wireEach(${text})` : "";
    add(at, "B004", `${call}: ${text} is a family of ports, and this takes one member of it${names.length ? `: ${names.join(", ")}` : ", and it has no member"}`, names.length ? `name one: ${names.join(", ")}${whole}` : "declare a member in the Program that has this family", sides);
  }

  /**
   * A member's end, or null after B003: the family has no such member, or it names a Program that is no part.
   * @param {Part} p @param {Handle} h  a member @param {At} at @param {string} call @param {Sides} sides @returns {Resolved | null}
   */
  function end(p, h, at, call, sides) {
    if (broken.has(p)) return null;
    const side = /** @type {"out" | "in"} */ (h.side), member = /** @type {string} */ (h.member);
    const declared = p.seams.families[side][h.name];
    const has = p.members[side][h.name] ?? {};
    const bad = memberProblem(h, declared, new Map(Object.entries(has)));
    if (bad) { add(at, "B003", `${call}: ${bad.message}`, bad.tip, sides); return null; }
    const to = has[member].to;
    if (to && !parts.has(p.program.held.get(to.part)?.program)) {
      const twin = [...parts.values()].some((x) => x.name === to.part);
      add(at, "B003", `${call}: ${handleText(h)} names ${to.part}.in.${inputName(to)}, and '${to.part}' is not a part of this composition${twin ? ` (the part of that name is another Program than the one '${p.name}' holds)` : ""}: every Program a member names is a part`, twin ? `hand .part and '${p.name}' the same Program: .part(${to.part}) with the value '${p.name}' was given` : `add the Program '${p.name}' holds: .part(${to.part})`, sides);
      return null;
    }
    return { part: p, end: /** @type {End} */ ({ program: h.program, part: h.part, dialect: h.dialect, side, name: portName(h.name, member), of: { port: h.name, member }, known: true }) };
  }

  /**
   * The input a `to` member names, as an end; null when its part did not build.
   * @param {Part} holder @param {import("./members.js").To} to @returns {Resolved | null}
   */
  function target(holder, to) {
    const p = parts.get(holder.program.held.get(to.part)?.program);
    if (!p || broken.has(p)) return null;
    return { part: p, end: /** @type {End} */ ({ program: p.program, part: p.name, dialect: p.dialectName, side: "in", name: inputName(to), ...(to.member !== undefined ? { of: { port: to.name, member: to.member } } : {}), known: true }) };
  }

  /**
   * A `.wireEach` or `.leave` argument that is a handle of a part, or null after S102.
   * @param {unknown} v @param {At} at @param {string} call @param {string} what @returns {{ p: Part, h: Handle } | null}
   */
  function handled(v, at, call, what) {
    if (!isHandle(v)) { add(at, "S102", `${call}: ${typeof v === "string" ? JSON.stringify(v) : String(typeof v === "object" && v !== null ? "that" : v)} is not ${what}`, `${call}(<part>.out.<port>${call === ".leave" ? ".<member>" : ""})`); return null; }
    const h = handleInfo(v);
    const p = parts.get(h.program);
    if (!p) { add(at, "S102", `${call}: ${handleText(h)} is a handle of a part not in the composition`, `add it first: .part(${h.part})`); return null; }
    return broken.has(p) ? null : { p, h };
  }

  /** The `to` family a handle's port is, or undefined. @param {Part} p @param {Handle} h */
  const toFamily = (p, h) => (h.side === "out" && p.seams.families?.out[h.name]?.family === "to" ? p.seams.families.out[h.name] : undefined);

  /**
   * Reads the .wireEach and .leave calls against the .wire calls, says what is wrong or uncovered, and gives the wires
   * .wireEach stands for, in the families' member order, wherever its line is.
   * @template O
   * @param {Array<GlueCall & { at: At }>} calls @param {(o: unknown) => O | string} wireOptions @param {(v: unknown) => string} describe
   * @param {(a: unknown, b: unknown) => Sides} callSides
   * @returns {Array<{ at: At, from: Resolved, to: Resolved, options: O }>}
   */
  function covered(calls, wireOptions, describe, callSides) {
    /** @type {Set<string>} */
    const wired = new Set();
    /** @type {Map<string, At>} */
    const left = new Map();
    /** @type {Array<{ part: string, port: string, at: At, options: O | null }>} */
    const each = [];
    for (const c of calls) {
      if (c.kind === "wire" && isHandle(c.from)) {
        const h = handleInfo(c.from);
        if (h.member !== undefined && parts.has(h.program)) wired.add(`${h.part}.${portName(h.name, h.member)}`);
      } else if (c.kind === "leave") {
        const got = handled(c.member, c.at, ".leave", "a member of a `to` family");
        if (!got) continue;
        const { p, h } = got;
        const sides = callSides(c.member, undefined);
        if (h.family) { family(p, h, c.at, ".leave", sides); continue; }
        if (h.member === undefined || !toFamily(p, h)) { add(c.at, "S125", `.leave(${handleText(h)}): ${h.member === undefined ? "that is no member of a family" : `'${h.name}' is a family of ${h.side === "in" ? "inputs" : "outputs"} named by the Program, not a \`to\` family`}: only a member of a \`to\` family is left, since only it names an input that would go without`, "remove the .leave: an output nothing wires goes nowhere already", sides); continue; }
        end(p, h, c.at, ".leave", sides);
        left.set(`${p.name}.${portName(h.name, h.member)}`, c.at);
      } else if (c.kind === "wireEach") {
        const got = handled(c.family, c.at, ".wireEach", "a `to` family");
        if (!got) continue;
        const { p, h } = got;
        const text = handleText(h);
        if (!h.family || !toFamily(p, h)) {
          const why = h.member !== undefined ? "is one member" : !h.family ? "is no family" : "is an each family, whose members name no input";
          add(c.at, "B004", `.wireEach(${text}): ${text} ${why}, and .wireEach takes a \`to\` family`, "write each wire: .wire(<from>, <to>)", callSides(c.family, undefined));
          continue;
        }
        if (each.some((e) => e.part === p.name && e.port === h.name)) { add(c.at, "S102", `.wireEach(${text}) is called twice for one family`, "call it once"); continue; }
        const options = wireOptions(c.options);
        if (typeof options === "string") add(c.at, "S102", `.wireEach(${text}, ${describe(c.options)}): ${options}`, `.wireEach(${text}, { delay: true }), each option optional`);
        each.push({ part: p.name, port: h.name, at: c.at, options: typeof options === "string" ? null : options });
      }
    }

    const live = [...parts.values()].filter((p) => !broken.has(p) && p.seams.families);
    const byName = new Map(live.map((p) => [p.name, p]));
    const families = live.flatMap((p) => Object.entries(p.seams.families.out).filter(([, f]) => f.family === "to").map(([port]) => ({ part: p.name, port, members: Object.entries(p.members.out[port] ?? {}).map(([member, m]) => ({ member, to: m.to })) })));
    const found = coverage(families, wired, new Set(left.keys()), each);
    for (const key of found.both) add(/** @type {At} */ (left.get(key)), "S124", `.leave names ${key.replace(".", ".out.")}, and a .wire starts from it: a member is wired or left, not both`, "remove the .leave, or the .wire");
    for (const i of found.empty) add(each[i].at, "S127", `.wireEach(${each[i].part}.out.${each[i].port}) wires nothing: the family has no member, since '${each[i].part}' names no input there`, `name an input in '${each[i].part}', or remove the line`, {}, "warning");
    for (const u of found.uncovered) {
      const p = /** @type {Part} */ (byName.get(u.part));
      const member = `${u.part}.out.${portName(u.port, u.member)}`, into = `${u.to.part}.in.${inputName(u.to)}`;
      const first = parts.has(p.program.held.get(u.to.part)?.program) ? "" : `add .part(${u.to.part}), then `;
      add(p.at, "S126", `${member} is sent by '${u.part}' and neither delivered nor left: no .wire starts from it, no .wireEach covers it and no .leave names it, so nothing is delivered from it`, `${first}write .wire(${member}, ${into}), or .wireEach(${u.part}.out.${u.port}) for every member, or .leave(${member})`, { from: { part: p.name, dialect: p.dialectName, port: `out.${portName(u.port, u.member)}` } }, "warning");
    }

    /** @type {Array<{ at: At, from: Resolved, to: Resolved, options: O }>} */
    const wires = [];
    for (const x of found.expand) {
      const { at, options } = each[x.call];
      if (options === null) continue;
      const p = /** @type {Part} */ (byName.get(x.from.part));
      const h = /** @type {Handle} */ ({ program: p.program, part: p.name, dialect: p.dialectName, side: "out", name: x.from.port, member: x.from.member, known: true });
      const from = end(p, h, at, ".wireEach", {});
      const to = from && target(p, x.to);
      if (from && to) wires.push({ at, from, to, options });
    }
    return wires;
  }

  return { family, end, covered };
}
