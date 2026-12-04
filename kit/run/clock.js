// The run's clock source, read from the composed record's `clock` (kit/workbench's clock.js): the run infers nothing.
// "display": a display's frames may drive it (the real-time driver logs each one). "none": nothing moves its time but
// an input, so every part steps on demand, no frame is ever logged, and the driver's frame() moves nothing. What a run
// with no clock cannot hold is N016: a part that must tick, a rebuild to one, a frame input.

import { CLOCKS, isClock } from "../workbench/clock.js";
import { qText } from "../define/rational.js";

/** @import { ClockSource } from "../workbench/clock.js" */

/**
 * The composed record's clock source, or why it has none (N007: a record the workbench check would not have built).
 * @param {{ clock?: unknown }} composed @returns {{ ok: true, clock: ClockSource } | { ok: false, message: string }}
 */
export function clockSourceOf(composed) {
  if (isClock(composed.clock)) return { ok: true, clock: composed.clock };
  const sources = Object.values(CLOCKS).map((s) => `"${s}"`).join(" or ");
  return { ok: false, message: `the composed record's \`clock\` is ${composed.clock === undefined ? "missing" : JSON.stringify(composed.clock)}, and a run's clock source is ${sources} (the workbench check gives every record one, "display" when the workbench declares none), so the run cannot tell what moves its time` };
}

/**
 * Why a part cannot be in a run with this clock source, or null: with no clock, a tick or frame part would never step.
 * @param {ClockSource} source @param {{ name: string, dialect: string }} part @param {import("../define/runtime.js").Clock} clock  the part's own, from its runtime
 */
export function tickProblem(source, part, clock) {
  if (source !== CLOCKS.none || clock.kind === "demand") return null;
  const rate = clock.kind === "tick" ? `ticks every ${qText(clock.period)} s` : "steps every display frame";
  return `part '${part.name}' (${part.dialect}) ${rate}, and the composed record's clock is "none": the run steps only when an input arrives, so the part would never step on its own. Declare .clock("display") in the workbench (or drop its .clock call), or give the ${part.dialect} runtime clock: () => ({ demand: true })`;
}

/** Whether a run with this clock source logs and takes display frames. @param {ClockSource} source */
export const takesFrames = (source) => source !== CLOCKS.none;

/**
 * Whether a run with this clock source keeps checkpoints past the start, for a rewind. Only a run that moves in time has
 * a timeline to go back along (Ben, 2026-12-04); a run with no clock changes only at an input, its history is the input
 * log (replay is the oracle), and a rewind of it, which only a test or a reader makes, runs from the start checkpoint.
 * @param {ClockSource} source
 */
export const keepsTimeline = (source) => source !== CLOCKS.none;
