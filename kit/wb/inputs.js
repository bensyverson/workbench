// What a play is sent (`--input`): timed records on a part's Event input that no wire feeds, or on a page Control, and
// a part's params and arguments (edits.js). Each is judged before the play, by the run's and the page's own checks, and
// then handed to the run as its input log's entries, as a package test's records are (kit/page's runTests).

import { createSession } from "../page/host/session.js";
import { RunError } from "../run/index.js";
import { stampOf } from "../package/index.js";
import { isPagePart, PAGE, scopedName } from "../workbench/page.js";
import { didYouMean } from "../lower/codes.js";
import { parseQ, q, add, cmp } from "../define/rational.js";
import { toQ } from "../run/seconds.js";
import { portsOf } from "./show.js";
import { isValue } from "./read.js";
import { bad, list, direct, quoted, paramItem, argItem, applier, refusalOf } from "./edits.js";

const FORM = "<T>:<part>.in.<input>=<json>, <T>:<part>.param.<name>=<value>, <T>:<part>.arg.<address>=<value> or <T>:page.out.<control>=<json>";
const ADDRESSES = "<part>.in.<input>, <part>.param.<name>, <part>.arg.<address> or page.out.<control>";

/**
 * The inputs judged: the run's log entries as given, how many seconds the last is stamped at, its stamp as the run
 * takes it, and each stamp after 0 once, in order.
 * @typedef {{ entries: Array<Record<string, any>>, last: number, lastStamp: number | import("../define/rational.js").Q, later: Array<number | import("../define/rational.js").Q>, specs: Array<{ spec: string, seconds: number }> }} Sent
 */

/** @typedef {import("./edits.js").Parsed} Parsed */
/** @typedef {import("./edits.js").Item} Item */

/** One flag's text as its stamp, address and record. @param {string} spec @returns {Parsed} */
function parse(spec) {
  const colon = spec.indexOf(":"), equals = spec.indexOf("=");
  const shape = `write --input '${FORM}'`;
  /** @param {string} why @param {string} remedy */
  const no = (why, remedy) => bad(/** @type {Parsed} */ ({ spec }), why, remedy);
  if (colon < 0 || (equals >= 0 && equals < colon)) throw no(`--input takes ${FORM}, and there is no <T>: before the address`, shape);
  const T = spec.slice(0, colon);
  const stamp = /^\d+\/\d+$/.test(T) ? T : /^\d+(\.\d+)?$/.test(T) ? Number(T) : null;
  const seconds = stamp === null ? null : stampOf(stamp);
  if (stamp === null || seconds === null) throw no(`"${T}" is not a stamp`, "give <T> as seconds, at least 0, or <n>/<d> as rows print an instant, with a denominator up to a million");
  if (equals < 0) throw no("there is no record after the address", `write --input '${T}:${spec.slice(colon + 1)}=<json>'`);
  const address = spec.slice(colon + 1, equals), text = spec.slice(equals + 1);
  /** @type {unknown} */
  let value;
  try { value = JSON.parse(text); } catch (e) {
    const plain = ["param", "arg"].includes(address.split(".")[1]);
    throw no(`its ${plain ? "value" : "record"} is not JSON (${e instanceof Error ? e.message : e})`, plain
      ? `write the value as JSON (a string in double quotes), the whole flag in single quotes: --input '${T}:${address}=<value>'`
      : `write the record as JSON, the whole flag in single quotes: --input '${T}:${address}={"<field>": <value>}'`);
  }
  return { spec, T, stamp, seconds, address, value };
}

/** @param {Parsed} p @param {any} loaded @param {any} session @returns {Item[]} what one flag puts in the run's log */
function itemsOf(p, loaded, session) {
  const composed = loaded.composed;
  const [head, side, ...rest] = p.address.split(".");
  const name = rest.join(".");
  if (head === PAGE) {
    if (side !== "out" || !name) throw bad(p, "a page Control is page.out.<control>", `write --input '${p.T}:page.out.${name || side || "<control>"}=<json>'`);
    return controlItems(p, name, loaded, session);
  }
  const parts = composed.parts.filter((/** @type {any} */ x) => !isPagePart(x));
  const names = parts.map((/** @type {any} */ x) => x.name);
  const part = parts.find((/** @type {any} */ x) => x.name === head);
  const shape = `an address is ${ADDRESSES}`;
  if (!part) throw bad(p, `there is no part "${head}": its parts are ${list(names)}.${didYouMean(head, names)}`, `name one of ${list(names)}; ${shape}`);
  if (side === "param" && name) return [paramItem(direct(p), head, name, p.value, loaded, session)];
  if (side === "arg" && name) return [argItem(direct(p), head, name, p.value, loaded, session)];
  const inputs = portsOf(loaded, part).filter((x) => x.side === "in");
  const inputNames = inputs.map((x) => x.address.slice(`${head}.in.`.length));
  if (side === "out" && name) throw bad(p, `${p.address} is an output, and --input sends to an input`, `read it with --tap ${p.address}, or name an input of ${head}: ${list(inputNames)}`);
  if (side !== "in" || !name) {
    // a name may be an input, a param or both
    const kinds = side === undefined ? [] : [...(inputNames.includes(side) ? ["in"] : []), ...(Object.hasOwn(session.recordOf(head).params ?? {}, side) ? ["param"] : [])];
    const meant = kinds.length ? ` Did you mean ${kinds.map((k) => `'${head}.${k}.${side}'`).join(" or ")}?` : "";
    const forms = (kinds.length ? kinds : ["in"]).map((k) => `--input '${p.T}:${head}.${k === "in" ? "in.<input>=<json>" : "param.<name>=<value>"}'`);
    throw bad(p, `${shape}.${meant}`, `write ${forms.join(" or ")}`);
  }
  const port = inputs.find((x) => x.address === p.address);
  if (!port) throw bad(p, `part ${head} has no input "${name}" (its inputs: ${list(inputNames)}).${didYouMean(name, inputNames)}`, inputNames.length ? `name one of ${list(inputNames)}` : "send to a part that has inputs, or to a page Control; wb show <target> lists both");
  const dialect = loaded.runtimes.find((/** @type {any} */ r) => r.dialect.name === part.dialect).dialect;
  if (isValue(dialect, name, "in")) {
    const events = inputNames.filter((n) => !isValue(dialect, n, "in"));
    throw bad(p, `${p.address} is a value input, and --input sends a record to an Event input (its Event inputs: ${list(events)})`, "send to an Event input; a value input reads what a wire feeds it, else its default");
  }
  const wire = composed.wires.find((/** @type {any} */ w) => w.to === p.address);
  if (wire) {
    const fromPage = wire.from.startsWith(`${PAGE}.out.`);
    throw bad(p, `a wire feeds ${p.address} (from ${wire.from}), so nothing else can send to it`, fromPage
      ? `send it to the Control, in the Control's own seam: --input '${p.T}:${wire.from}=<json>'`
      : "leave that wire out of the workbench file to send it yourself, or send an input to what feeds it");
  }
  const entry = { kind: "in", T: p.stamp, part: head, name, value: p.value };
  const refusal = refusalOf(session, entry);
  if (refusal) throw bad(p, refusal.message, `write the record in the input's seam, ${port.seam}; a field with a default may be left out`);
  return [entry];
}

/**
 * The part whose UI declares the Control a page name says, shared or `<part>.<control>`; `shared`: the name is a
 * part's, and the part shares that Control, since a wire takes the shared one into it. A bare name is never a part's
 * own Control.
 * @param {string} name @param {any} loaded @param {Record<string, any>} controls  the page's
 */
function declarerOf(name, loaded, controls) {
  for (const part of loaded.composed.parts) {
    if (isPagePart(part)) continue;
    const declared = loaded.packages.find((/** @type {any} */ x) => x.name === part.dialect).loaded.ui?.controls ?? {};
    const prefixed = name.startsWith(`${part.name}.`);
    const control = prefixed ? name.slice(part.name.length + 1) : name;
    if (!Object.hasOwn(declared, control)) continue;
    const own = Object.hasOwn(controls, scopedName(part.name, control));
    if (!prefixed && own) continue;
    const shared = loaded.composed.wires.some((/** @type {any} */ w) => w.from === `${PAGE}.out.${control}` && w.to.startsWith(`${part.name}.in.`));
    return { part: /** @type {string} */ (part.name), control, shared: prefixed && !own && shared };
  }
  return null;
}

/**
 * What a Control with `to` writes at the release of the record sent: its param set, or its argument edited.
 * @param {Parsed} p @param {{ part: string, to: string, value: unknown }} w @param {any} loaded @param {any} session @returns {Item}
 */
function written(p, w, loaded, session) {
  /** @type {import("./edits.js").Sender} */
  const sender = { p, lead: `${p.address} writes ${w.to}, and `, flag: (v) => `--input '${p.T}:${p.address}=${quoted({ .../** @type {object} */ (p.value), value: v })}'` };
  return w.to.startsWith("param.") ? paramItem(sender, w.part, w.to.slice(6), w.value, loaded, session) : argItem(sender, w.part, w.to.slice(4), w.value, loaded, session);
}

/** What to write for a Control's record the page refused. @param {Parsed} p @param {string} seam */
function recordRemedy(p, seam) {
  const bare = typeof p.value !== "object";
  return `write the record in the Control's seam, ${seam}, inside what the Control declares${bare ? `: --input '${p.T}:${p.address}=${quoted({ value: p.value })}'` : ""}`;
}

/**
 * A Control with `to` and no input: nothing is logged but what its release writes.
 * @param {Parsed} p @param {any} control  as the page lists it @param {any} loaded @param {any} session @returns {Item[]}
 */
function localItems(p, control, loaded, session) {
  const problem = session.page.controlProblem(control.name, p.value);
  const w = session.page.controlWrites(control.name, p.value);
  if (w?.disabled) {
    const remedy = w.to.startsWith("param.") ? `set the param itself: --input '${p.T}:${w.part}.${w.to}=<value>'` : `write that argument as a literal at a call of its own in ${loaded.sourceName}`;
    throw bad(p, `the Control ${p.address} cannot write ${w.to}: ${w.disabled.message}`, remedy);
  }
  if (problem || !w) throw bad(p, problem?.message ?? `the Control ${p.address} writes nothing`, recordRemedy(p, control.seam));
  return [written(p, w, loaded, session)];
}

/** @param {Parsed} p @param {string} name @param {any} loaded @param {any} session @returns {Item[]} */
function controlItems(p, name, loaded, session) {
  const composed = loaded.composed;
  const controls = /** @type {Record<string, any>} */ (composed.parts.find(isPagePart)?.controls ?? {});
  const wired = Object.keys(controls).filter((n) => composed.wires.some((/** @type {any} */ w) => w.from === `${PAGE}.out.${n}`));
  if (!wired.includes(name)) {
    const locals = /** @type {any[]} */ (session.page.controls()).filter((c) => c.local);
    const local = locals.find((c) => c.name === name);
    if (local) return localItems(p, local, loaded, session);
    // a name the page has is a Control no wire takes, whatever parts have their own of it
    const scoped = Object.hasOwn(controls, name) ? [] : [...wired.filter((n) => controls[n].control === name), ...locals.filter((c) => c.control === name).map((c) => c.name)].map((n) => `${PAGE}.out.${n}`);
    const declarer = scoped.length ? null : declarerOf(name, loaded, controls);
    if (declarer?.shared) throw bad(p, `part ${declarer.part} shares the Control ${declarer.control}, so there is no ${p.address}`, `send it to the shared Control, --input '${p.T}:page.out.${declarer.control}=<json>', or give ${declarer.part} its own by deleting its wire from page.out.${declarer.control} in the workbench file`);
    if (declarer) {
      const input = `${declarer.part}.in.${declarer.control}`;
      const fed = composed.wires.find((/** @type {any} */ w) => w.to === input)?.from;
      throw bad(p, `${p.address} is not on the page: no wire takes it`, fed
        ? `${input} is fed by ${fed}: ${fed.startsWith(`${PAGE}.out.`) ? `send to that Control, --input '${p.T}:${fed}=<json>'` : "send an input to what feeds it, or delete that wire to play the input from the page"}`
        : `${input} is hidden: remove .hide(${input}) from the workbench file, or send to the input, --input '${p.T}:${input}=<json>'`);
    }
    const all = [...wired, ...locals.map((c) => c.name)];
    const near = didYouMean(name, all) || didYouMean(name, all.map((n) => controls[n]?.control ?? n));
    throw bad(p, `there is no page Control "${name}" (the page's Controls: ${list(all)}).${near}`, scoped.length ? `name it with its part: ${scoped.join(" or ")}` : `name one of ${list(all)}`);
  }
  const entry = { kind: "control", T: p.stamp, part: PAGE, name, value: p.value };
  const remedy = recordRemedy(p, controls[name].seam);
  const refusal = refusalOf(session, entry);
  if (refusal) throw bad(p, refusal.message, remedy);
  // a keyed Control's instances and their ranges are the page's to judge: the run's check is the seam alone
  if (controls[name].keyed) {
    const problem = session.page.controlProblem(name, p.value);
    if (problem) throw bad(p, problem.message, remedy);
  }
  // one that cannot be written plays its input alone, and the page lists why (H011)
  const w = session.page.controlWrites(name, p.value);
  return w && !w.disabled ? [entry, written(p, w, loaded, session)] : [entry];
}

/**
 * The run's log entries for each flag, in the order given. Each is judged in stamp order against what the ones before it
 * made: their design changes are in force on the session, and where a param wire can move a param, so is the time up to
 * the stamp.
 * @param {Parsed[]} parsed @param {any} loaded @param {any} session
 * @param {import("../core/load.js").LoadEnv} env @param {() => boolean} expired
 */
async function entriesFor(parsed, loaded, session, env, expired) {
  const run = session.page.run;
  const judge = applier(loaded, session, env);
  const wired = loaded.composed.wires.some((/** @type {any} */ w) => w.to.split(".")[1] === "param");
  /** @type {Array<Array<Record<string, any>>>} */
  const entries = [];
  for (const [i, p] of [...parsed.entries()].sort(([, a], [, b]) => a.seconds - b.seconds)) {
    if (wired && !advance(run, toQ(asTime(p)), expired)) throw bad(p, "the wall guard fired while the judging run was taken to its stamp, so it was not judged", "send it at an earlier <T>, or give the run more real time (--wall-guard <seconds>)");
    const made = [];
    for (const item of itemsOf(p, judge.loaded, session)) made.push(...(wired || "edit" in item || item.kind === "param" ? await judge.apply(item) : [item]));
    entries[i] = made;
  }
  return entries.flat();
}

/**
 * Runs to `to`, a second at a time, so the wall guard can stop a long way; false when it did, short of `to`.
 * @param {any} run @param {import("../define/rational.js").Q} to @param {() => boolean} expired
 */
function advance(run, to, expired) {
  while (cmp(run.T, to) < 0) {
    if (expired()) return false;
    const second = add(run.T, q(1));
    run.runUntil(cmp(second, to) < 0 ? second : to);
  }
  return true;
}

/** A flag's stamp as the run takes it. @param {Parsed} p */
const asTime = (p) => (typeof p.stamp === "string" ? parseQ(p.stamp) : p.stamp);

/**
 * Judges each flag's text against a composition that built. Throws a BadRequest for the first, by stamp, that cannot be
 * sent. Null when there is none, or the composition cannot start a run, which the play then reports.
 * @param {string[]} specs @param {any} loaded @param {number} seed
 * @param {import("../core/load.js").LoadEnv} env @param {() => boolean} expired @returns {Promise<Sent | null>}
 */
export async function judgeInputs(specs, loaded, seed, env, expired) {
  if (!specs.length) return null;
  const parsed = specs.map(parse);
  /** @type {ReturnType<typeof createSession>} */
  let session;
  // a session of its own, never started, to ask: what it is sent is no part of the play
  try { session = createSession(loaded, { requestFrame: () => {}, run: { seed } }); } catch (e) {
    if (e instanceof RunError) return null;
    throw e;
  }
  try {
    const entries = await entriesFor(parsed, loaded, session, env, expired);
    const sorted = [...parsed].sort((a, b) => a.seconds - b.seconds);
    const end = sorted[sorted.length - 1];
    const later = new Map(sorted.filter((p) => p.seconds > 0).map((p) => [p.seconds, asTime(p)]));
    return { entries, last: end.seconds, lastStamp: asTime(end), later: [...later.values()], specs: parsed.map(({ spec, seconds }) => ({ spec, seconds })) };
  } finally { session.stop(); }
}
