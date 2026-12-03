// What a play is sent (`--input`): timed records on a part's Event input that no wire feeds, or on a wired page
// Control. Each is judged before the play, by the run's and the page's own checks for whether the record fits, and
// then handed to the run as its input log's entries, as a package test's records are (kit/page's runTests).

import { createSession } from "../page/host/session.js";
import { RunError } from "../run/index.js";
import { stampOf } from "../package/index.js";
import { isPagePart, PAGE, scopedName } from "../workbench/page.js";
import { didYouMean } from "../lower/codes.js";
import { parseQ } from "../define/rational.js";
import { portsOf } from "./show.js";
import { BadRequest, isValue } from "./read.js";

const FORM = "<T>:<part>.in.<input>=<json> or <T>:page.out.<control>=<json>";

/**
 * The inputs judged: the run's log entries as given, how many seconds the last is stamped at, its stamp as the run
 * takes it, and each stamp after 0 once, in order.
 * @typedef {{ entries: Array<Record<string, any>>, last: number, lastStamp: number | import("../define/rational.js").Q, later: Array<number | import("../define/rational.js").Q>, specs: Array<{ spec: string, seconds: number }> }} Sent
 */

/** @typedef {{ spec: string, T: string, stamp: number | string, seconds: number, address: string, value: unknown }} Parsed */

/** @param {string} spec @param {string} why @param {string} remedy */
const bad = (spec, why, remedy) => new BadRequest(`--input ${spec}: ${why}`, remedy);

/** One flag's text as its stamp, address and record. @param {string} spec @returns {Parsed} */
function parse(spec) {
  const colon = spec.indexOf(":"), equals = spec.indexOf("=");
  const shape = `write --input '${FORM}'`;
  if (colon < 0 || (equals >= 0 && equals < colon)) throw bad(spec, `--input takes ${FORM}, and there is no <T>: before the address`, shape);
  const T = spec.slice(0, colon);
  const stamp = /^\d+\/\d+$/.test(T) ? T : /^\d+(\.\d+)?$/.test(T) ? Number(T) : null;
  const seconds = stamp === null ? null : stampOf(stamp);
  if (stamp === null || seconds === null) throw bad(spec, `"${T}" is not a stamp`, "give <T> as seconds, at least 0, or <n>/<d> as rows print an instant, with a denominator up to a million");
  if (equals < 0) throw bad(spec, "there is no record after the address", `write --input '${T}:${spec.slice(colon + 1)}=<json>'`);
  const address = spec.slice(colon + 1, equals), text = spec.slice(equals + 1);
  /** @type {unknown} */
  let value;
  try { value = JSON.parse(text); } catch (e) {
    throw bad(spec, `its record is not JSON (${e instanceof Error ? e.message : e})`, `write the record as JSON, the whole flag in single quotes: --input '${T}:${address}={"<field>": <value>}'`);
  }
  return { spec, T, stamp, seconds, address, value };
}

/** @param {string[]} names */
const list = (names) => names.join(", ") || "none";

/** @param {Parsed} p @param {any} loaded @param {any} session @returns {Record<string, any>} the run's log entry */
function entryOf(p, loaded, session) {
  const composed = loaded.composed;
  const [head, side, ...rest] = p.address.split(".");
  const name = rest.join(".");
  if (head === PAGE) {
    if (side !== "out" || !name) throw bad(p.spec, "a page Control is page.out.<control>", `write --input '${p.T}:page.out.${name || side || "<control>"}=<json>'`);
    return controlEntry(p, name, loaded, session);
  }
  const parts = composed.parts.filter((/** @type {any} */ x) => !isPagePart(x));
  const names = parts.map((/** @type {any} */ x) => x.name);
  const part = parts.find((/** @type {any} */ x) => x.name === head);
  const shape = `an address is <part>.in.<input> or page.out.<control>`;
  if (!part) throw bad(p.spec, `there is no part "${head}": its parts are ${list(names)}.${didYouMean(head, names)}`, `name one of ${list(names)}; ${shape}`);
  const inputs = portsOf(loaded, part).filter((x) => x.side === "in");
  const inputNames = inputs.map((x) => x.address.slice(`${head}.in.`.length));
  if (side === "out" && name) throw bad(p.spec, `${p.address} is an output, and --input sends to an input`, `read it with --tap ${p.address}, or name an input of ${head}: ${list(inputNames)}`);
  if (side !== "in" || !name) {
    const meant = side !== undefined && inputNames.includes(side) ? ` Did you mean '${head}.in.${side}'?` : "";
    throw bad(p.spec, `${shape}.${meant}`, `write --input '${p.T}:${head}.in.<input>=<json>'`);
  }
  const port = inputs.find((x) => x.address === p.address);
  if (!port) throw bad(p.spec, `part ${head} has no input "${name}" (its inputs: ${list(inputNames)}).${didYouMean(name, inputNames)}`, inputNames.length ? `name one of ${list(inputNames)}` : "send to a part that has inputs, or to a page Control; wb show <target> lists both");
  const dialect = loaded.runtimes.find((/** @type {any} */ r) => r.dialect.name === part.dialect).dialect;
  if (isValue(dialect, name, "in")) {
    const events = inputNames.filter((n) => !isValue(dialect, n, "in"));
    throw bad(p.spec, `${p.address} is a value input, and --input sends a record to an Event input (its Event inputs: ${list(events)})`, "send to an Event input; a value input reads what a wire feeds it, else its default");
  }
  const wire = composed.wires.find((/** @type {any} */ w) => w.to === p.address);
  if (wire) {
    const fromPage = wire.from.startsWith(`${PAGE}.out.`);
    throw bad(p.spec, `a wire feeds ${p.address} (from ${wire.from}), so nothing else can send to it`, fromPage
      ? `send it to the Control, in the Control's own seam: --input '${p.T}:${wire.from}=<json>'`
      : "leave that wire out of the workbench file to send it yourself, or send an input to what feeds it");
  }
  const entry = { kind: "in", T: p.stamp, part: head, name, value: p.value };
  const refusal = session.page.run.refusal(entry);
  if (refusal) throw bad(p.spec, refusal.message, `write the record in the input's seam, ${port.seam}; a field with a default may be left out`);
  return entry;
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

/** @param {Parsed} p @param {string} name @param {any} loaded @param {any} session */
function controlEntry(p, name, loaded, session) {
  const composed = loaded.composed;
  const controls = /** @type {Record<string, any>} */ (composed.parts.find(isPagePart)?.controls ?? {});
  const wired = Object.keys(controls).filter((n) => composed.wires.some((/** @type {any} */ w) => w.from === `${PAGE}.out.${n}`));
  if (!wired.includes(name)) {
    const local = session.page.controls().find((/** @type {any} */ c) => c.local && c.name === name);
    if (local) throw bad(p.spec, `the Control ${p.address} writes straight to ${local.to}: it has no input, so there is no record to send`, "send to a wired page Control or an Event input; wb show <target> lists both");
    // a name the page has is a Control no wire takes, whatever parts have their own of it
    const scoped = Object.hasOwn(controls, name) ? [] : wired.filter((n) => controls[n].control === name).map((n) => `${PAGE}.out.${n}`);
    const declarer = scoped.length ? null : declarerOf(name, loaded, controls);
    if (declarer?.shared) throw bad(p.spec, `part ${declarer.part} shares the Control ${declarer.control}, so there is no ${p.address}`, `send it to the shared Control, --input '${p.T}:page.out.${declarer.control}=<json>', or give ${declarer.part} its own by deleting its wire from page.out.${declarer.control} in the workbench file`);
    if (declarer) {
      const input = `${declarer.part}.in.${declarer.control}`;
      const fed = composed.wires.find((/** @type {any} */ w) => w.to === input)?.from;
      throw bad(p.spec, `${p.address} is not on the page: no wire takes it`, fed
        ? `${input} is fed by ${fed}: ${fed.startsWith(`${PAGE}.out.`) ? `send to that Control, --input '${p.T}:${fed}=<json>'` : "send an input to what feeds it, or delete that wire to play the input from the page"}`
        : `${input} is hidden: remove .hide(${input}) from the workbench file, or send to the input, --input '${p.T}:${input}=<json>'`);
    }
    const near = didYouMean(name, wired) || didYouMean(name, wired.map((n) => controls[n].control ?? n));
    throw bad(p.spec, `there is no page Control "${name}" (the wired page Controls: ${list(wired)}).${near}`, scoped.length ? `name it with its part: ${scoped.join(" or ")}` : `name one of ${list(wired)}`);
  }
  const entry = { kind: "control", T: p.stamp, part: PAGE, name, value: p.value };
  const remedy = `write the record in the Control's seam, ${controls[name].seam}, inside what the Control declares`;
  const refusal = session.page.run.refusal(entry);
  if (refusal) throw bad(p.spec, refusal.message, remedy);
  // a keyed Control's instances and their ranges are the page's to judge: the run's check is the seam alone
  if (controls[name].keyed) {
    const problem = session.page.controlProblem(name, p.value);
    if (problem) throw bad(p.spec, problem.message, remedy);
  }
  return entry;
}

/**
 * Judges each flag's text against a composition that built. Throws a BadRequest for the first that cannot be sent.
 * Null when there is none, or the composition cannot start a run, which the play then reports.
 * @param {string[]} specs @param {any} loaded @param {number} seed @returns {Sent | null}
 */
export function judgeInputs(specs, loaded, seed) {
  if (!specs.length) return null;
  const parsed = specs.map(parse);
  /** @type {ReturnType<typeof createSession>} */
  let session;
  // a session of its own, never started, to ask: nothing it is asked is logged
  try { session = createSession(loaded, { requestFrame: () => {}, run: { seed } }); } catch (e) {
    if (e instanceof RunError) return null;
    throw e;
  }
  try {
    const entries = parsed.map((p) => entryOf(p, loaded, session));
    const sorted = [...parsed].sort((a, b) => a.seconds - b.seconds);
    const end = sorted[sorted.length - 1];
    const asTime = (/** @type {Parsed} */ p) => (typeof p.stamp === "string" ? parseQ(p.stamp) : p.stamp);
    const later = new Map(sorted.filter((p) => p.seconds > 0).map((p) => [p.seconds, asTime(p)]));
    return { entries, last: end.seconds, lastStamp: asTime(end), later: [...later.values()], specs: parsed.map(({ spec, seconds }) => ({ spec, seconds })) };
  } finally { session.stop(); }
}
