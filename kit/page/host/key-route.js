// Whose a key event is, the page's own widgets' or the run's (main.js). Pure, so it is tested without a DOM.

/** The host's time scrubber (index.html). */
const SCRUBBER = "scrub";
/** The elements a person types in or picks from, which keep their keys; a slider passes them on to the run. */
const FIELDS = Object.freeze(["INPUT", "SELECT", "TEXTAREA"]);

/**
 * Whether a key event goes to the run. A key pressed on the scrubber moves it, and sent on it would be a new input,
 * which discards the history being looked at. A key let go there still reaches the run: one pressed before the focus
 * moved would otherwise stay held. @param {{ type: string, target: any }} e
 */
export function forRun({ type, target }) {
  if (type === "keydown" && target.id === SCRUBBER) return false;
  return !FIELDS.includes(target.tagName) || target.getAttribute("type") === "range";
}
