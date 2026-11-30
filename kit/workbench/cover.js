// What `.wireEach` and `.leave` say of the members of the `to` families (S124 to S127, and S102 and B004 for a call
// that takes none), and the wires `.wireEach` stands for. The decisions of coverage are members.js's.

import { coverage, inputName, portName } from "./members.js";
import { holdsSame, isStray } from "../define/held.js";
import { handleForm, formText, partSide } from "./parts.js";
import { atCall, atPart } from "./report.js";

/** @import { Part, End } from "./parts.js" */
/** @import { Report, At } from "./report.js" */
/** @import { Options } from "./wire-check.js" */

/**
 * @param {Map<string, Part>} parts @param {{ end: (v: unknown, want: string[], at: At, call: string) => End | null }} ends @param {any} ctx @param {Report} report
 * @param {{ wired: Set<string>, attempted: Set<string>, each: unknown[][], left: unknown[], options: (args: unknown[], at: number) => Options | null }} calls
 *   `wired`: each member some `.wire` starts from, as `<part>.<port>.<member>`; `options`: a `.wireEach` call's, from its
 *   arguments, or null when they were refused; `attempted`: each input some call wires, to which each member a
 *   `.wireEach` covers adds its own, however the wire fares
 * @returns {Array<{ at: At, from: End, to: End, options: Options }>}  the wires `.wireEach` stands for, in the families' member order
 */
export function cover(parts, ends, ctx, report, calls) {
  const isTo = (/** @type {Part} */ p, /** @type {string} */ side, /** @type {string} */ name) => side === "out" && p.families.out[name]?.family === "to";

  /** @type {Map<string, number>} */
  const left = new Map();
  calls.left.forEach((v, index) => {
    const at = atCall("leave", index);
    const h = handleForm(v);
    const p = h && parts.get(h.part);
    if (!h || !p || h.family) return;
    // refused already: it only keeps the namesake's member from being said to be uncovered too
    if (isStray(v)) {
      const member = h.member !== undefined ? `${p.name}.${portName(h.name, h.member)}` : null;
      if (member && !calls.wired.has(member)) left.set(member, index);
      return;
    }
    if (h.member === undefined || !isTo(p, h.side, h.name)) {
      if (!Object.hasOwn(p.ports.out, h.member === undefined ? h.name : portName(h.name, h.member)) && !Object.hasOwn(p.families.out, h.name)) return;
      report.error(at, "S125", `.leave(${formText(h)}): ${h.member === undefined ? "that is no member of a family" : `'${h.name}' is a family of ${h.side === "in" ? "inputs" : "outputs"} named by the Program, not a \`to\` family`}: only a member of a \`to\` family is left, since only it names an input that would go without`, "remove the .leave: an output nothing wires goes nowhere already", { from: { ...partSide(p), port: `${h.side}.${h.name}` } });
      return;
    }
    // left however its end fares: a refused member has its own diagnostic, and is not also uncovered
    ends.end(v, ["out"], at, ".leave");
    left.set(`${p.name}.${portName(h.name, h.member)}`, index);
  });

  /** @type {Array<{ part: string, port: string, index: number, options: Options | null }>} */
  const each = [];
  calls.each.forEach((args, index) => {
    const at = atCall("wireEach", index);
    const h = handleForm(args[0]);
    const p = h && parts.get(h.part);
    if (!h || !p || !h.family || !p.families.out[h.name]) return;
    const text = `${h.part}.${h.side}.${h.name}`;
    // a stray handle's call covers the namesake's family, so nothing more is said of it, and wires nothing
    const stray = isStray(args[0]);
    if (stray && (!isTo(p, h.side, h.name) || calls.each.some((a, i) => i !== index && !isStray(a[0]) && handleForm(a[0])?.part === h.part && handleForm(a[0])?.name === h.name))) return;
    if (!isTo(p, h.side, h.name)) { report.error(at, "B004", `.wireEach(${text}): ${text} is an each family, whose members name no input, and .wireEach takes a \`to\` family`, "write each wire: .wire(<from>, <to>)", { from: { ...partSide(p), port: `${h.side}.${h.name}` } }); return; }
    if (each.some((e) => e.part === p.name && e.port === h.name)) { report.error(at, "S102", `.wireEach(${text}) is called twice for one family`, "call it once"); return; }
    each.push({ part: p.name, port: h.name, index, options: stray ? null : calls.options(args, index) });
  });

  const families = [...parts.values()].flatMap((p) => Object.entries(p.families.out).filter(([, f]) => f.family === "to").map(([port, f]) => ({ part: p.name, port, members: Object.entries(f.members).map(([member, m]) => ({ member, to: /** @type {import("./members.js").To} */ (m.to) })) })));
  const found = coverage(families, calls.wired, new Set(left.keys()), each);
  for (const key of found.both) report.error(atCall("leave", /** @type {number} */ (left.get(key))), "S124", `.leave names ${key.replace(".", ".out.")}, and a .wire starts from it: a member is wired or left, not both`, "remove the .leave, or the .wire");
  for (const i of found.empty) report.warn(atCall("wireEach", each[i].index), "S127", `.wireEach(${each[i].part}.out.${each[i].port}) wires nothing: the family has no member, since '${each[i].part}' names no input there`, `name an input in '${each[i].part}', or remove the line`);
  for (const u of found.uncovered) {
    const member = `${u.part}.out.${portName(u.port, u.member)}`, into = `${u.to.part}.in.${inputName(u.to)}`;
    const first = holdsSame(ctx, u.part, u.to.part) ? "" : `add .part(${u.to.part}), then `;
    report.warn(atPart(u.part), "S126", `${member} is sent by '${u.part}' and neither delivered nor left: no .wire starts from it, no .wireEach covers it and no .leave names it, so nothing is delivered from it`, `${first}write .wire(${member}, ${into}), or .wireEach(${u.part}.out.${u.port}) for every member, or .leave(${member})`, { from: { ...partSide(/** @type {Part} */ (parts.get(u.part))), port: `out.${portName(u.port, u.member)}` } });
  }

  /** @type {Array<{ at: At, from: End, to: End, options: Options }>} */
  const wires = [];
  for (const x of found.expand) {
    const { index, options } = each[x.call];
    calls.attempted.add(`${x.to.part}.${x.to.name}${x.to.member !== undefined ? `.${x.to.member}` : ""}`);
    if (options === null) continue;
    const at = atCall("wireEach", index);
    const from = ends.end({ part: x.from.part, side: "out", name: x.from.port, member: x.from.member }, ["out"], at, ".wireEach");
    const to = from && ends.end({ part: x.to.part, side: "in", name: x.to.name, ...(x.to.member !== undefined ? { member: x.to.member } : {}) }, ["in"], at, ".wireEach");
    if (from && to) wires.push({ at, from, to, options });
  }
  return wires;
}
