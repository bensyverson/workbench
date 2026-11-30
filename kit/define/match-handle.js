// A handle() argument at a call, and its record form read again: which side, and one member of a Program or a whole
// family of it. What the part's Program holds and declares is judged later (grammar.js's heldProblems).

import { isHandle, handleInfo, handleText } from "./handles.js";
import { describeValue, isKitValue, programOf } from "./programs.js";
import { isPlainObject } from "./tags.js";
import { an } from "./codes.js";

/** Text that reads as a handle, which a call wrote in quotes. */
export const HANDLE_TEXT = /^[A-Za-z_$][\w$]*\.(out|in|frame|param|view)(\.[A-Za-z_$][\w$]*)+$/;

/**
 * A record form read again: `{ part, side, name }`, with `member` for one member of a family, or `family: true`.
 * @param {unknown} v @param {string[]} sides @param {boolean} wantsFamily
 */
function recordForm(v, sides, wantsFamily) {
  if (!isPlainObject(v) || isKitValue(v)) return null;
  const { part, side, name, member, family, ...more } = v;
  if (typeof part !== "string" || typeof name !== "string" || !sides.includes(/** @type {string} */ (side)) || Object.keys(more).length) return null;
  if (wantsFamily ? family !== true || member !== undefined : family !== undefined || (member !== undefined && typeof member !== "string")) return null;
  return { part, side: /** @type {string} */ (side), name, ...(typeof member === "string" ? { member } : {}), ...(wantsFamily ? { family: true } : {}) };
}

/**
 * @param {any} s  the handle() spec @param {unknown} v @param {Array<string | number>} path
 * @param {import("./shapes.js").Found} out @param {boolean} call  a call's own value, not a record's form
 * @param {(m: string, tip?: string, extra?: { kind?: true, unquote?: string }) => unknown} fail  B004 at this place
 * @returns {unknown}  the record form
 */
export function matchHandle(s, v, path, out, call, fail) {
  const sides = /** @type {string[]} */ (Array.isArray(s.sides) ? s.sides : [s.sides]);
  const { of, kind, family: wantsFamily } = /** @type {{ of: string, kind?: string, family?: boolean }} */ (s.opts);
  const asked = kind === undefined ? {} : { kind };
  if (!call) {
    const r = recordForm(v, sides, wantsFamily === true);
    if (!r) return fail(`expected a handle's record form, { part, side, name${wantsFamily ? ", family: true" : ""} } with the side ${sides.join(" or ")}, got ${describeValue(v)}`, "", { kind: true });
    out.handles.push({ of, ...r, path, ...asked });
    return r;
  }
  const member = `<part>.${sides[0]}.<${wantsFamily ? "port" : "member"}>`;
  if (!isHandle(v)) {
    const text = typeof v === "string" && HANDLE_TEXT.test(v) ? v : undefined;
    const tip = text ? `write the handle, not text: ${text}, without the quotes`
      : programOf(v) ? `a Program is not one of its members: name one, ${member}`
      : `pass a handle of a Program this one holds as ${an(of)}: ${member}`;
    return fail(`expected a handle (${wantsFamily ? "a family on " : ""}${sides.join(" or ")} of ${an(of)}), got ${describeValue(v)}`, tip, { kind: true, ...(text ? { unquote: text } : {}) });
  }
  const h = handleInfo(v);
  if (!sides.includes(h.side)) return fail(`${handleText(v)} is ${an(h.side)} handle, and this takes ${sides.join(" or ")}`, `pass ${sides.map((x) => `${h.part}.${x}.<${wantsFamily ? "port" : "member"}>`).join(" or ")}`);
  const dialect = /** @type {any} */ (h.program).g.dialect;
  if (wantsFamily && !h.family) {
    const families = Object.keys(dialect.seams.families?.[h.side] ?? {});
    return fail(`this takes a family, and ${handleText(v)} is ${h.member === undefined ? "a port" : "one member"}`, families.length ? `pass one of ${h.part}'s families: ${families.map((n) => `${h.part}.${h.side}.${n}`).join(", ")}` : `the ${dialect.name} Dialect declares no family of ${h.side === "in" ? "inputs" : "outputs"}`, { kind: true });
  }
  if (!wantsFamily && h.family) {
    const members = [.../** @type {any} */ (h.program).familyMembers(h.side, h.name).keys()];
    return fail(`${handleText(v)} is a family, not a port, and this takes one member of it${members.length ? `: ${members.join(", ")}` : ", and it has no member yet"}`, `name one: ${members.length ? members.map((m) => `${handleText(v)}.${m}`).join(", ") : `${handleText(v)}.<member>, once '${h.part}' has it`}`, { kind: true });
  }
  // known at the call: the port's kind, which picks the form of a oneOf. Refusing it is heldProblems' (B003)
  let event;
  if (h.family || h.member !== undefined) {
    const f = dialect.seams.families[h.side][h.name];
    event = f.family === "to" || f.seam.kind === "event";
  } else if (h.known) {
    const port = dialect.seams?.[h.side]?.[h.name];
    if (port?.seam) event = port.seam.kind === "event";
  }
  const off = kind !== undefined && event !== undefined && event !== (kind === "event");
  const record = { part: h.part, side: h.side, name: h.name, ...(h.member !== undefined ? { member: h.member } : {}), ...(h.family ? { family: true } : {}) };
  out.handles.push({ of, ...record, form: record, path, program: h.program, known: h.known, ...asked, ...(off ? { off: /** @type {const} */ (true) } : {}) });
  return record;
}
