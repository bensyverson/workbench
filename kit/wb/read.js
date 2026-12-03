// What a run did, read at one instant: parts' states and text views, the records an Event output pushed by then and
// a value output's value then. What may be asked is judged here, before the play.

import { parseQ, qText, toNumber } from "../define/rational.js";
import { isPagePart } from "../workbench/index.js";

/** What cannot be asked of this target: the face answers `bad_request` with the remedy. */
export class BadRequest extends Error {
  /** @param {string} message @param {string} remedy */
  constructor(message, remedy) {
    super(message);
    this.name = "BadRequest";
    this.remedy = remedy;
  }
}

/**
 * What to read. `state`: true for every part, or one part's name or several; `taps`: outputs, `<part>.out.<output>`; `at`: the
 * instant, seconds or "<n>/<d>" (where the play ends, by default).
 * @typedef {{ state?: boolean | string | string[], taps?: string[], at?: number | string }} ReadOptions
 */

/**
 * @typedef {{ part: string, state: unknown, text: string | null, stopped: { at: string | null, code: string } | null }} PartRead
 * @typedef {{ address: string, kind: "event", records: Array<{ T: string, record: unknown }> } | { address: string, kind: "value", value: unknown }} TapRead
 * @typedef {{ at: string, asked?: string, state?: PartRead[], taps?: TapRead[] }} Read
 */

/**
 * The options judged against the composition: the instant as the run takes it and in seconds, the parts whose state is
 * read, each output asked as a value or an Event output, and the handles the run must keep.
 * @typedef {{ at: number | string | null, seconds: number | null, states: string[] | null, outputs: Array<{ address: string, part: string, port: string, value: boolean }>, taps: string[] }} Asked
 */

const AT = /^(?:\d+(?:\.\d+)?|\d+\/[1-9]\d*)$/;

/** @param {number | string} at @returns {{ at: number | string, seconds: number }} */
function instantOf(at) {
  const written = typeof at === "number" ? at >= 0 : AT.test(at);
  const parts = String(at).split("/").map(Number);
  const rational = typeof at === "string" && at.includes("/");
  const seconds = rational ? parts[0] / parts[1] : Number(at);
  // past these the run cannot hold the instant exactly, or at all
  if (!written || !(seconds <= Number.MAX_SAFE_INTEGER) || (rational && !parts.every(Number.isSafeInteger))) {
    throw new BadRequest(`--at takes an instant, seconds or <n>/<d>, not "${at}"`, "give --at the T a row prints, or seconds");
  }
  return { at: rational ? at : seconds, seconds };
}

/** Whether a port is a value, by name; a family's members are `<family>.<member>`. @param {any} dialect @param {string} port @param {"in" | "out"} [side] */
export function isValue(dialect, port, side = "out") {
  // an own port: `constructor` and `__proto__` are no ports
  const own = Object.hasOwn(dialect.seams[side], port) ? dialect.seams[side][port] : null;
  if (own) return own.seam.kind !== "event";
  const dot = port.indexOf(".");
  const family = dot < 0 ? null : dialect.seams.families?.[side]?.[port.slice(0, dot)];
  return Boolean(family?.seam?.kind && family.seam.kind !== "event");
}

/** @param {any[]} parts @param {any[]} runtimes @returns {string[]} */
const valueOutputs = (parts, runtimes) => parts.flatMap((p) => Object.entries(runtimes.find((r) => r.dialect.name === p.dialect).dialect.seams.out)
  .filter(([, o]) => /** @type {any} */ (o).seam.kind !== "event").map(([name]) => `${p.name}.out.${name}`));

/** @param {ReadOptions} options @param {any} composed @param {any[]} runtimes @returns {Asked | null} */
export function asking(options, composed, runtimes) {
  const handles = options.taps ?? [];
  if (!options.state && !handles.length) return null;
  const parts = composed.parts.filter((/** @type {any} */ p) => !isPagePart(p));
  const names = parts.map((/** @type {any} */ p) => p.name);
  /** @param {string} name */
  const mustPart = (name) => {
    const part = parts.find((/** @type {any} */ p) => p.name === name);
    if (!part) throw new BadRequest(`there is no part "${name}": its parts are ${names.join(", ")}`, "name one of the parts listed");
    return part;
  };
  const instant = options.at === undefined ? null : instantOf(options.at);
  const wanted = typeof options.state === "string" ? [options.state] : Array.isArray(options.state) ? options.state : [];
  const asked = new Set(wanted.map((name) => mustPart(name).name));
  const states = !options.state ? null : options.state === true ? names : names.filter((/** @type {string} */ name) => asked.has(name));
  const outputs = handles.map((address) => {
    const [part, side, ...rest] = address.split(".");
    if (side !== "out" || !rest.length) throw new BadRequest(`--tap takes <part>.out.<output>, not "${address}"`, "name an output by its part, `out` and its name");
    const port = rest.join(".");
    const dialect = runtimes.find((r) => r.dialect.name === mustPart(part).dialect).dialect;
    return { address, part, port, value: isValue(dialect, port) };
  });
  return { at: instant?.at ?? null, seconds: instant?.seconds ?? null, states, outputs, taps: [...new Set(outputs.filter((o) => !o.value).map((o) => o.address))] };
}

/**
 * The run's refusal of a tap that is no Event output, as a BadRequest that lists the value outputs too; any other
 * error is null.
 * @param {unknown} error @param {Asked | null} asked @param {any} composed @param {any[]} runtimes
 */
export function tapRefusal(error, asked, composed, runtimes) {
  // kit/run's createTaps throws a plain Error, whose message lists the Event outputs
  if (!asked?.taps.length || !(error instanceof Error) || !error.message.startsWith("tap '")) return null;
  const values = valueOutputs(composed.parts.filter((/** @type {any} */ p) => !isPagePart(p)), runtimes);
  return new BadRequest(`${error.message}; the value outputs are ${values.join(", ") || "none"}`, "tap one of the outputs listed");
}

/**
 * A value a run holds as JSON data: a typed array is a list, and a number JSON cannot hold is its name.
 * @param {unknown} v @returns {unknown}
 */
function plain(v) {
  if (typeof v === "number") return Number.isFinite(v) ? v : String(v);
  if (typeof v === "bigint") return String(v);
  if (v === undefined || typeof v === "function") return null;
  if (v === null || typeof v !== "object") return v;
  if (Array.isArray(v) || ArrayBuffer.isView(v)) return Array.from(/** @type {ArrayLike<unknown>} */ (v), plain);
  return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, plain(x)]));
}

/** @param {() => unknown} output @returns {unknown} */
function valueOf(output) {
  try { return plain(output()); } catch (e) {
    // kit/run's refusal of a name the part lacks lists the ones it has
    const message = e instanceof Error ? e.message : String(e);
    if (message.startsWith("run.output:")) throw new BadRequest(message.slice("run.output: ".length), "tap one of the outputs listed");
    return `threw: ${message}`;
  }
}

/**
 * Moves the played run to the instant asked and reads it. Everything the play reports must have been taken first: a
 * rewind takes back what came later. `cut`: the play ended early, so it is not run on.
 * @param {any} session @param {Asked} asked @param {boolean} cut @returns {Read}
 */
export function readRun(session, asked, cut) {
  const run = session.page.run;
  const reached = asked.seconds === null || run.seconds >= asked.seconds - 1e-9;
  if (asked.at !== null && reached) run.rewind(asked.at);
  /** @type {Read} */
  const read = { at: qText(run.T) };
  if (asked.at !== null && !reached && cut) read.asked = String(asked.at);
  if (asked.states) {
    read.state = asked.states.map((part) => {
      const stop = run.stopped(part);
      const state = run.state(part);
      return { part, state: plain(state), text: state === null || state === undefined ? null : session.partText(part) || null, stopped: stop ? { at: stop.T, code: stop.code } : null };
    });
  }
  if (asked.outputs.length) {
    // a tap's record says its instant in seconds; the run's own instants give it as the diagnostics write one
    const instants = new Map(run.hashes.map((/** @type {{ T: string }} */ h) => [toNumber(parseQ(h.T)), h.T]));
    read.taps = asked.outputs.map(({ address, part, port, value }) => value
      ? { address, kind: /** @type {const} */ ("value"), value: valueOf(() => run.output(part, port)) }
      : { address, kind: /** @type {const} */ ("event"), records: run.tapped(address).map((/** @type {{ T: number, record: unknown }} */ r) => ({ T: instants.get(r.T) ?? String(r.T), record: plain(r.record) })) });
  }
  return read;
}
