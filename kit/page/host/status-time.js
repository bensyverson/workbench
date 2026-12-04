// What the host's status line says for the run's time. With a display's clock T is seconds. With clock "none" nothing
// moves T but an input, one millisecond each, so T is a place in the input log and "s" would be a lie: the line says
// how many inputs the shown state comes after (after a scrub, the place scrubbed to, not the log's length; an input
// taken before the instant at 0 is folded into it and not counted).

/**
 * @param {{ seconds: number, clock: string }} status  a page's `status()`
 * @returns {string}
 */
export function timeLabel(status) {
  if (status.clock !== "none") return `T ${status.seconds.toFixed(2)} s`;
  const inputs = Math.round(status.seconds * 1000);
  return `after ${inputs} ${inputs === 1 ? "input" : "inputs"}`;
}

/**
 * The whole status line. A paused run takes a Control's input only when it next runs, so one that waits is said:
 * without it a drag on a paused page looks like nothing happened.
 * @param {{ seconds: number, clock: string, paused: boolean }} status  @param {boolean} waiting  the session snapshot's
 * @returns {string}
 */
export function statusText(status, waiting) {
  const paused = !status.paused ? "" : waiting ? " (paused: an input waits for Resume)" : " (paused)";
  return `${timeLabel(status)}${paused}`;
}

/**
 * What the transport row shows. The timeline follows the clock source (Ben, 2026-12-04): a run with clock "none" moves
 * only at an input, so Pause, Step and the scrubber have nothing to act on and are hidden. A halted page (its frame loop
 * threw) keeps the row, since Resume is what starts the loop again.
 * @param {{ timeline: boolean, status: { halted: unknown } }} snap  a session's snapshot
 * @returns {{ transport: boolean, scrub: boolean }}
 */
export function transportShown(snap) {
  return { transport: snap.timeline || !!snap.status.halted, scrub: snap.timeline };
}
