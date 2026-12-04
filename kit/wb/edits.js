// A design change a play is sent: a param set (the run's `param` input, as a slider logs it) and an argument edited (the
// `rebuild` input a Grip's drag or a view's wb-edit logs: the part built with the argument overridden), each by address
// or as what a Control with `to` writes at its release. Judged by the run's and the page's own checks, on a session
// that holds what was sent before it, as the page's run does when a person sends it.

import { writeBack, LITERAL_FIX } from "../page/writeback.js";
import { textFileOf } from "../core/text-file.js";
import { reloadText } from "../core/load.js";
import { fileSiteOf, overriddenBy } from "../define/index.js";
import { misfit } from "../define/params.js";
import { cmp } from "../define/rational.js";
import { toQ } from "../run/seconds.js";
import { didYouMean } from "../lower/codes.js";
import { BadRequest } from "./read.js";

/** @typedef {{ spec: string, T: string, stamp: number | string, seconds: number, address: string, value: unknown }} Parsed */
/**
 * How a refusal names what was sent and writes a value out for it: the flag's address, and the JSON that sends `v`
 * there (a Control sends its record, the value inside it).
 * @typedef {{ p: Parsed, lead: string, flag: (v: unknown) => string }} Sender
 */
/** @typedef {{ edit: { sender: Sender, part: string, address: string, value: unknown, text: string } }} PendingEdit  `text`: the file as its write leaves it */
/** @typedef {Record<string, any> | PendingEdit} Item  a run log entry, or an argument edit still to be built */

/** How many of a part's Grip targets a refusal of an unknown address names. */
const TARGETS_NAMED = 4;

/** @param {Parsed} p @param {string} why @param {string} remedy */
export const bad = (p, why, remedy) => new BadRequest(`--input ${p.spec}: ${why}`, remedy);

/** @param {string[]} names */
export const list = (names) => names.join(", ") || "none";

/** The sender of a flag that names its target itself. @param {Parsed} p @returns {Sender} */
export const direct = (p) => ({ p, lead: "", flag: (v) => `--input '${p.T}:${p.address}=${quoted(v)}'` });

/** A value as the JSON a flag in single quotes holds: a quote mark in a string is written as its escape. @param {unknown} v */
export const quoted = (v) => JSON.stringify(v).replaceAll("'", "\\u0027");

/** @param {unknown} v @returns {unknown} the value of a lone `{ value }` record, sent where a value goes */
const unwrapped = (v) => (v !== null && typeof v === "object" && !Array.isArray(v) && Object.keys(v).join() === "value" ? /** @type {any} */ (v).value : undefined);

/** What to send instead of a value a param does not take. @param {Sender} s @param {unknown} value @param {Record<string, any>} decl */
function paramRemedy(s, value, decl) {
  const inner = unwrapped(value);
  if (inner !== undefined && !misfit(inner, decl)) return `send the value itself, not a record: ${s.flag(inner)}`;
  if (Array.isArray(decl.options)) return `send one of ${decl.options.map((/** @type {unknown} */ o) => JSON.stringify(o)).join(", ")}: ${s.flag(decl.value)}`;
  if (typeof decl.value === "boolean") return `send true or false: ${s.flag(decl.value)}`;
  if (typeof decl.value !== "number") return `send a ${typeof decl.value}, in double quotes: ${s.flag(decl.value)}`;
  const { min, max } = decl;
  const range = typeof min === "number" && typeof max === "number" ? ` from ${min} to ${max}` : typeof min === "number" ? ` of at least ${min}` : typeof max === "number" ? ` of at most ${max}` : "";
  const near = typeof value === "number" ? Math.min(max ?? Infinity, Math.max(min ?? -Infinity, value)) : decl.value;
  return `send a number${range}: ${s.flag(Number.isFinite(near) ? near : decl.value)}`;
}

/**
 * What the judging session's run would refuse an entry for: at its stamp, or, when the session has reached that stamp,
 * put in force at once.
 * @param {any} session @param {Record<string, any>} entry
 */
export function refusalOf(session, entry) {
  const run = session.page.run;
  return run.refusal(cmp(toQ(entry.T), run.T) > 0 ? entry : { ...entry, T: undefined });
}

/** @param {Sender} s @param {string} part @param {string} name @param {unknown} value @param {any} loaded @param {any} session @returns {Item} the run's param input */
export function paramItem(s, part, name, value, loaded, session) {
  const { p } = s;
  const decls = session.recordOf(part).params ?? {};
  const names = Object.keys(decls);
  if (!Object.hasOwn(decls, name)) {
    throw bad(p, `${s.lead}part ${part} has no param "${name}" (its params: ${list(names)}).${didYouMean(name, names)}`, names.length ? `name one of ${names.map((n) => `${part}.param.${n}`).join(", ")}` : "this part declares no param: wb show <target> lists what it takes");
  }
  const wire = loaded.composed.wires.find((/** @type {any} */ w) => w.to === `${part}.param.${name}`);
  if (wire) throw bad(p, `${s.lead}a wire sets ${part}.param.${name} (from ${wire.from}), and sets it again whenever the two differ, so nothing else can set it`, `leave .wire(${wire.from}, ${part}.param.${name}) out of the workbench file to set it yourself, or send to what feeds ${wire.from}`);
  const entry = { kind: "param", T: p.stamp, part, name, value };
  const refusal = refusalOf(session, entry);
  if (refusal) {
    const why = misfit(value, decls[name]);
    throw bad(p, `${s.lead}${why ? `${part}.param.${name} ${why}` : refusal.message}`, paramRemedy(s, value, decls[name]));
  }
  return entry;
}

/** @param {number} n @param {{ min?: number, max?: number, above?: number, below?: number, whole?: boolean }} site @returns {{ why: string, near: number | null } | null} */
function outOfBounds(n, site) {
  if (site.min !== undefined && n < site.min) return { why: `${n} is below the minimum ${site.min}`, near: site.min };
  if (site.max !== undefined && n > site.max) return { why: `${n} is above the maximum ${site.max}`, near: site.max };
  if (site.above !== undefined && n <= site.above) return { why: `${n} is not above ${site.above}`, near: null };
  if (site.below !== undefined && n >= site.below) return { why: `${n} is not below ${site.below}`, near: null };
  if (site.whole && !Number.isInteger(n)) return { why: `${n} is not a whole number`, near: Math.round(n) };
  return null;
}

/** The addresses a part's Grips write now: the only ones the kit can list. @param {string} part @param {any} session */
function gripTargets(part, session) {
  const targets = session.page.grips().filter((/** @type {any} */ g) => g.part === part && !g.disabled && g.to.startsWith("arg.")).map((/** @type {any} */ g) => `${part}.${g.to}`);
  return [...new Set(targets)].slice(0, TARGETS_NAMED);
}

/** @param {unknown} v @returns {v is Record<string, unknown>} */
const isObject = (v) => v !== null && typeof v === "object" && !Array.isArray(v);

/**
 * What to send instead of a whole object, which is no one literal: one of its fields that can be written, with the
 * value sent for it where one was. Null for an argument that is no object or has no such field, and for a Control, whose
 * target its package says.
 * @param {Sender} s @param {string} part @param {string} to @param {unknown} held @param {unknown} sent @param {any} session
 * @returns {string | null}
 */
function fieldRemedy(s, part, to, held, sent, session) {
  if (s.lead || !isObject(held)) return null;
  const fields = Object.keys(held).filter((k) => !isObject(held[k]) && !session.page.writeProblem(part, `${to}.${k}`));
  if (!fields.length) return null;
  const field = fields.find((k) => isObject(sent) && Object.hasOwn(sent, k)) ?? fields[0];
  const value = isObject(sent) && Object.hasOwn(sent, field) ? sent[field] : held[field];
  return `that argument is an object, so write one field at a time, at ${part}.${to}.<field> (here ${list(fields)}): --input '${s.p.T}:${s.p.address}.${field}=${quoted(value)}'`;
}

/** @param {Sender} s @param {string} part @param {string} address @param {unknown} value @param {any} loaded @param {any} session @returns {PendingEdit} */
export function argItem(s, part, address, value, loaded, session) {
  const { p } = s;
  const to = `arg.${address}`;
  const record = session.recordOf(part);
  const site = fileSiteOf(record, to);
  if (!site) {
    const grips = gripTargets(part, session);
    throw bad(p, `${s.lead}no call of part ${part}'s Program is at ${to}`, `write the address as ${part}.arg.<tag>.<slot>#<n>:<i>.<path> (kit/API.md, "Targets and Grips"; a once slot has no #<n>)${grips.length ? `; the part's Grips write, among others, ${grips.join(", ")}` : ""}`);
  }
  const literal = `write that argument as a literal at a call of its own in ${loaded.sourceName}`;
  const unwritable = session.page.writeProblem(part, to);
  if (unwritable) throw bad(p, `${s.lead}the page cannot write ${to} of part ${part}: ${unwritable.message}`, fieldRemedy(s, part, to, site.value, value, session) ?? (unwritable.fix && unwritable.fix !== LITERAL_FIX ? unwritable.fix : literal));
  const written = writeBack(loaded.source, record, to, value, textFileOf(loaded));
  if (!written.ok) throw bad(p, `${s.lead}${written.message}`, `send a value of the kind the argument holds, such as the one it holds now: ${s.flag(site.value)}`);
  const numbers = /** @type {unknown[]} */ ([value].flat(Infinity)).filter((n) => typeof n === "number");
  for (const n of numbers) {
    const out = outOfBounds(/** @type {number} */ (n), site);
    if (out) throw bad(p, `${s.lead}${to}: ${out.why}`, out.near !== null && numbers.length === 1 && typeof value === "number" ? `send a value the argument takes: ${s.flag(out.near)}` : "send a value inside the bounds the message gives");
  }
  return { edit: { sender: s, part, address, value, text: written.text } };
}

/** Whether an override at `address` lies inside the argument or value at `outer`. @param {string} address @param {string} outer */
const inside = (address, outer) => address.startsWith(`${outer}.`) || address.startsWith(`${outer}[`);

/**
 * Puts items in force on the judging session, in stamp order, and gives the run's log entry for each. An argument edit
 * goes in as the page's release does (the new text, installed), so what comes after is judged against it; its entry in
 * the play is a rebuild by the file with every edit of the part so far and the params set by then, which unsets the
 * params the page's did.
 * @param {any} loaded @param {any} session @param {import("../core/load.js").LoadEnv} env
 */
export function applier(loaded, session, env) {
  const run = session.page.run;
  /** The load of the text in force on the session. */
  let now = loaded;
  /** Each part's overrides so far. @type {Map<string, Map<string, unknown>>} */
  const args = new Map();
  /** Each part's last record built with them. @type {Map<string, Record<string, any>>} */
  const last = new Map();
  return {
    get loaded() { return now; },
    /** @param {Item} item @returns {Promise<Record<string, any>>} */
    async apply(item) {
      if (!("edit" in item)) {
        const { T: _, ...atOnce } = item;
        run.inputNow(atOnce);
        return item;
      }
      const { sender: s, part, address, value, text } = item.edit;
      const remedy = `send a value the Program accepts, such as the one it holds now: ${s.flag(fileSiteOf(session.recordOf(part), `arg.${address}`)?.value)}`;
      /** @param {unknown} why */
      const unbuilt = (why) => bad(s.p, `${s.lead}part ${part} does not build with it: ${why}`, remedy);
      /** @param {Record<string, unknown>} values @param {Parameters<NonNullable<typeof loaded.rebuild>>[2]} more */
      const rebuilt = (values, more) => {
        try { return loaded.rebuild(part, values, more); } catch (e) { throw unbuilt(e instanceof Error ? e.message : e); }
      };
      let own = args.get(part) ?? new Map();
      // a param sent since the last edit may have moved or taken away the calls the earlier edits are on
      const before = last.get(part);
      const held = before && overriddenBy(before);
      if (held) own = new Map(Object.entries(overriddenBy(rebuilt(run.setParams(part), { args: held.args, from: held }))?.args ?? {}));
      args.set(part, own);
      // set again, it goes last, as the text's later write would, and what was written inside it is gone
      for (const a of own.keys()) if (a === address || inside(a, address)) own.delete(a);
      own.set(address, value);
      const set = run.setParams(part);
      let record = rebuilt(set, { args: Object.fromEntries(own) });
      // no view of this load is shown, and the play checks its own
      const next = await reloadText(now, text, { ...env, renderCheck: async () => [] });
      if (!next.composed) throw unbuilt(next.diagnostics.map((d) => d.text).join("; "));
      const logged = run.log.inputs.length;
      const installed = session.install(next);
      if (!installed.ok) throw bad(s.p, `${s.lead}part ${part} builds with it and does not start, or the run cannot take it as an edit: ${installed.why.replace(/, so it runs again.*$/, "")}`, remedy);
      now = next;
      const unset = run.log.inputs.slice(logged).find((/** @type {any} */ x) => x.part === part)?.unset;
      // an edit of a param's declaration unsets it, and the record is then built with what the new one declares
      if (unset?.some((/** @type {string} */ n) => Object.hasOwn(set, n))) record = rebuilt(run.setParams(part), { args: Object.fromEntries(own) });
      last.set(part, record);
      return { kind: "rebuild", T: s.p.stamp, part, record, ...(unset ? { unset } : {}) };
    },
  };
}
