// The input log: every outside event of a run, stamped with the workbench time T it applies at (at the first instant
// at or after it). A page Control's record (`control`), one record on an unwired Event input (`in`), a param change
// (`param`), a rebuild with its new record (`rebuild`), and each display frame the real-time driver ran (`frame`, with `capped` when the frame was longer than the
// catch-up cap). A param wire's input is a `param` input with `wire`, the output it came from (param-wires.js): the
// run makes it, stamped with the instant that made it, and applies it right after that instant; the log keeps it
// like any other. A run is a pure function of the composed record, the params and
// this log. What a person points at is a declared Control's record (`control`): the log has no kind of its own for
// it, and an input of the kind it had until 2026-11-29 is refused, N013.

import { q, qText, sub, toNumber } from "../define/rational.js";
import { overriddenBy, noteOverridden } from "../define/index.js";
import { RunError } from "./codes.js";

/** @import { Q } from "../define/rational.js" */

/** The first millisecond after `t`: the driver keeps its frame stamps, and an input's default stamp, to the millisecond. @param {Q} t */
export const afterMs = (t) => q(Math.floor((t.n * 1000) / t.d) + 1, 1000);

/** The kinds of input. */
export const INPUT_KINDS = Object.freeze(["control", "param", "rebuild", "frame", "in"]);

/** The kinds the log once had, each with what to log instead: an input of one is refused by code (N013), not as a malformed input. @type {Record<string, string>} */
const RETIRED_KINDS = Object.freeze({
  pointer: "what a person points at is a declared Control's record: declare the Control in the part's UI (controls), wire page.out.<control> to the part's Event input, and log { kind: \"control\", part: \"page\", name: \"<control>\", value: <record> }",
});

/**
 * One input as the scheduler holds it (T a rational; the log prints it as text). A rebuild that an edit of the
 * Program's text made carries that `text` whole, and may carry the host's number for the edit (`edit`), which tells
 * apart two edits that left one text. Neither says anything of which parts the composition has. `overrides` is what
 * the rebuild's record was built with (kit/define's `overriddenBy`), so a later build-time param keeps those edits.
 * @typedef {{ kind: "control" | "param" | "rebuild" | "frame" | "in", T: Q, part?: string, name?: string, value?: unknown, record?: Record<string, any>, trigger?: any, package?: { content?: string | null }, unset?: string[], overrides?: import("../define/sites.js").Overridden, text?: string, edit?: number, capped?: { wall: number, kept: number }, wire?: string }} Entry
 */
/** The Program's text an applied rebuild put in force, and the host's number for that edit. @typedef {{ readonly text: string, readonly edit?: number }} Edited */

/**
 * An input as given (T in seconds, a rational or its text), checked and stamped. One of a kind the log no longer has
 * throws a RunError (N013); any other malformed input, a plain Error.
 * @param {Record<string, any>} e @param {(t: any) => Q} toQ @returns {Entry}
 */
export function inputEntry(e, toQ) {
  if (e && typeof e === "object" && typeof e.kind === "string" && Object.hasOwn(RETIRED_KINDS, e.kind)) {
    const at = e.T === undefined || e.T === null ? "" : ` at ${typeof e.T === "object" ? qText(e.T) : e.T}`;
    throw new RunError([{ code: "N013", ...(typeof e.part === "string" ? { part: e.part } : {}), message: `a ${e.kind} input${at}${typeof e.part === "string" ? ` to ${e.part}` : ""}: the input log has no ${e.kind} kind (its kinds are ${INPUT_KINDS.join(", ")}), so it is not logged and the run is unchanged, and a log that holds one does not replay; ${RETIRED_KINDS[e.kind]}` }]);
  }
  if (!e || typeof e !== "object" || !INPUT_KINDS.includes(e.kind)) throw new Error(`an input is { kind, T, … } with kind ${INPUT_KINDS.join(", ")}, not ${JSON.stringify(e)}`);
  if (e.T === undefined || e.T === null) throw new Error(`an input needs its stamp T: ${JSON.stringify(e)}`);
  const T = toQ(e.T);
  if (e.kind !== "frame" && typeof e.part !== "string") throw new Error(`a ${e.kind} input names its part: ${JSON.stringify(e)}`);
  if ((e.kind === "control" || e.kind === "param" || e.kind === "in") && typeof e.name !== "string") throw new Error(`a ${e.kind} input names what it sets: ${JSON.stringify(e)}`);
  if (e.kind === "rebuild" && (e.record === null || typeof e.record !== "object")) throw new Error("a rebuild input carries the part's new built record");
  // anything else would keep values the record was built without, in a replay that can still answer ok
  if (e.kind === "rebuild" && e.unset !== undefined && !(Array.isArray(e.unset) && e.unset.every((/** @type {unknown} */ n) => typeof n === "string"))) throw new Error(`a rebuild input's unset is a list of param names or left out, not ${JSON.stringify(e.unset)}`);
  if (e.kind === "rebuild" && e.text !== undefined && typeof e.text !== "string") throw new Error(`a rebuild input's text is the Program's text, a string, or left out, not ${JSON.stringify(e.text)}`);
  if (e.kind === "rebuild" && e.edit !== undefined && !Number.isSafeInteger(e.edit)) throw new Error(`a rebuild input's edit is the host's number for the edit, a whole number, or left out, not ${JSON.stringify(e.edit)}`);
  if (e.kind !== "rebuild") return /** @type {Entry} */ ({ ...e, T });
  const plain = (/** @type {unknown} */ v) => v !== null && typeof v === "object" && !Array.isArray(v);
  if (e.overrides !== undefined && !(plain(e.overrides) && plain(e.overrides.args) && plain(e.overrides.at))) throw new Error(`a rebuild input's overrides are { args, at } or left out, not ${JSON.stringify(e.overrides)}`);
  const overrides = e.overrides ?? overriddenBy(e.record);
  if (!overrides) return /** @type {Entry} */ ({ ...e, T });
  // a log read back from text holds a copy of the record, which says what it was built with only through this
  noteOverridden(e.record, overrides);
  return /** @type {Entry} */ ({ ...e, T, overrides });
}

/** @param {number} x */
const r3 = (x) => Math.round(x * 1000) / 1000;

/**
 * The runs of capped frames in a log: each span's first and last frame, the wall time it took, the workbench time it
 * covered, and the ratio (N001: "ran at 0.13× for 2 s").
 * @param {Entry[]} entries @returns {Array<{ from: string, to: string, wall: number, workbench: number, ratio: number }>}
 */
export function slowdowns(entries) {
  /** @type {Array<{ from: string, to: string, wall: number, workbench: number, ratio: number }>} */
  const out = [];
  /** @type {Q | null} */
  let prev = null;
  /** @type {{ from: Q, to: Q, wall: number } | null} */
  let span = null;
  const close = () => {
    if (!span) return;
    const work = toNumber(sub(span.to, span.from));
    out.push({ from: qText(span.from), to: qText(span.to), wall: r3(span.wall), workbench: r3(work), ratio: r3(work / span.wall) });
    span = null;
  };
  for (const e of entries) {
    if (e.kind !== "frame") continue;
    if (e.capped) {
      if (!span) span = { from: prev ?? { n: 0, d: 1 }, to: e.T, wall: 0 };
      span.to = e.T;
      span.wall += e.capped.wall;
    } else close();
    prev = e.T;
  }
  close();
  return out;
}
