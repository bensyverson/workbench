// Argument overrides carried from one build of a Program to another (a build-time param rebuilds a part under an edit
// only a record holds: a preview's, or a host's own rebuild with `args`). An edit is held by where the code makes its
// call, since a param that adds or removes calls and instances renumbers addresses. Where calls share that place (a
// loop, a helper) only their order tells them apart, so an edit is carried only while as many calls are made there;
// else which one it was on cannot be told, and it is dropped.

import { GRAMMARS, HELD, fileSiteOf, parseAddress, tagsOf } from "./sites.js";
import { instancesOf } from "./lower.js";

/** @typedef {import("./sites.js").Overridden} Overridden */

/**
 * One call an address can reach: its Program's name, its instance's tag, and its place: the slot, line and column,
 * marked `+` for a call placed after another (site.js) and `*` for one made in another file than the Program's own.
 * The files are not named, since a log is replayed where each module has another URL.
 * @typedef {{ program: string, tag: string, call: ReturnType<typeof instancesOf>[number]["calls"][number], place: string }} Placed
 */

/** Every call of a record and of the Programs it holds, in record order. @param {object} record @returns {Placed[]} */
function placedCalls(record) {
  const records = [...new Set([record, ...(HELD.get(record) ?? [])])].filter((r) => GRAMMARS.has(r));
  /** @type {string | undefined} */
  let own;
  return records.flatMap((r) => {
    const instances = instancesOf(GRAMMARS.get(r), /** @type {Record<string, any>} */ (r));
    own ??= instances[0]?.at.file;
    const tags = tagsOf(instances);
    return instances.flatMap((inst, k) => inst.calls.map((call) => ({
      program: tags[0], tag: tags[k], call,
      place: `${call.slot}@${call.at.loc.start.line}:${call.at.loc.start.column}${call.at.after ? "+" : ""}${call.at.file === own ? "" : "*"}`,
    })));
  });
}

/**
 * Where a record makes the call an address reaches, as `at` holds it: its place, and when several calls are made there
 * which of how many (` <k>/<n>`). Null when the record has no such argument.
 * @param {object} record @param {Placed[]} calls  the record's (placedCalls) @param {string} address
 */
function whereIs(record, calls, address) {
  if (!fileSiteOf(/** @type {Record<string, any>} */ (record), `arg.${address}`)) return null;
  const a = /** @type {NonNullable<ReturnType<typeof parseAddress>>} */ (parseAddress(address));
  const hit = calls.find((c) => c.call.slot === a.slot && (c.call.once ? a.n === null : c.call.index === a.n) && (a.tag === c.tag || a.tag === `${c.program}/${c.tag}`));
  if (!hit) return null;
  const there = calls.filter((c) => c.place === hit.place);
  return there.length === 1 ? hit.place : `${hit.place} ${there.indexOf(hit)}/${there.length}`;
}

/** @type {WeakMap<object, { args: Record<string, unknown>, at?: Record<string, string> }>} */
const OVERRIDDEN = new WeakMap();

/** Says what a record was built with. @param {object} record @param {{ args: Record<string, unknown>, at?: Record<string, string> }} held */
export const noteOverridden = (record, held) => { OVERRIDDEN.set(record, held); };

/** What a record was built with, or undefined for one built with no override. @param {object} record @returns {Overridden | undefined} */
export function overriddenBy(record) {
  const held = OVERRIDDEN.get(record);
  // the places are found when first asked for: a preview nothing asks of costs no search
  if (held && !held.at) {
    const calls = placedCalls(record);
    held.at = Object.fromEntries(Object.keys(held.args).map((a) => [a, whereIs(record, calls, a) ?? ""]));
  }
  return /** @type {Overridden | undefined} */ (held);
}

const WHERE = /^(.*?)(?: (\d+)\/(\d+))?$/;
const ADDRESSED = /^(.*)\.([A-Za-z_$][\w$]*)(?:#\d+)?(:\d+.*)$/;

/** The address under which `record` has the call `where` says (whereIs), for the argument `address` names, or null. @param {object} record @param {Placed[]} calls @param {string} address @param {string} where */
function addressAt(record, calls, address, where) {
  const [, place, k = "0", n = "1"] = /** @type {RegExpExecArray} */ (WHERE.exec(where));
  const there = calls.filter((c) => c.place === place);
  const parts = ADDRESSED.exec(address);
  if (there.length !== Number(n) || !parts) return null;
  const target = there[Number(k)];
  const [, tag, , argument] = parts;
  const call = `.${target.call.slot}${target.call.once ? "" : `#${target.call.index}`}${argument}`;
  // as the edit wrote its tag, with a Program's name before it or without, where that still names the call
  const prefix = tag.includes("/") ? tag.slice(0, tag.indexOf("/") + 1) : "";
  const tags = [`${prefix}${target.tag}`, target.tag, `${target.program}/${target.tag}`];
  return tags.map((t) => `${t}${call}`).find((to) => whereIs(record, calls, to) === where) ?? null;
}

/**
 * Overrides as the same Program built again takes them: each at the address `record` has its call under, with those
 * whose call `record` does not make, or cannot tell from its neighbors, left out.
 * @param {object} record @param {Overridden} held @returns {Record<string, unknown>}
 */
export function followOverrides(record, held) {
  const calls = placedCalls(record);
  return Object.fromEntries(Object.entries(held.args).flatMap(([address, value]) => {
    const to = addressAt(record, calls, address, held.at[address]);
    return to === null ? [] : [[to, value]];
  }));
}

/**
 * The addresses of `before` whose edit `after` does not hold: the same value in the same argument of the same call, by
 * whatever address.
 * @param {Overridden} before @param {Overridden | undefined} after
 */
export function overridesLost(before, after) {
  const edit = (/** @type {Overridden} */ o, /** @type {string} */ a) => `${o.at[a]}${a.slice(a.lastIndexOf(":"))}=${JSON.stringify(o.args[a])}`;
  const kept = new Set(Object.keys(after?.args ?? {}).map((a) => edit(/** @type {Overridden} */ (after), a)));
  return Object.keys(before.args).filter((a) => !kept.has(edit(before, a)));
}
