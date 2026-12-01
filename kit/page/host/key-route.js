// Whose a key event is, the page's own widgets' or the run's (main.js). Pure, so it is tested without a DOM.

/** The host's time scrubber (index.html). */
const SCRUBBER = "scrub";
/** The keys that move a slider. */
const SLIDER_KEYS = Object.freeze(["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End", "PageUp", "PageDown"]);
/** The elements a person types in or picks from, which keep their keys; a slider passes them on to the run. */
const FIELDS = Object.freeze(["INPUT", "SELECT", "TEXTAREA"]);

/** What marks an element whose keys, pressed inside it, are its own (the request panel). */
const OWN_KEYS = "[data-own-keys]";

/**
 * Whether the run may prevent the default of a key it took: only where the press would have been its own. A checkbox or
 * a button acts when Space is let go, which must not be lost to a release the run is only told of.
 * @param {{ code: string, target: any }} e
 */
export const runsDefault = ({ code, target }) => forRun({ type: "keydown", code, target });

/**
 * Whether a key event goes to the run. A key let go always does, wherever the focus is: one pressed before the focus
 * moved would otherwise stay held. A key pressed does not inside an element marked `data-own-keys`, nor in a field
 * other than a slider. A key that moves the scrubber, pressed on it, is the scrubber's: sent on, it would be a new
 * input, which discards the history being looked at. Every other key goes on, since the scrubber keeps the focus after
 * a drag. @param {{ type: string, code: string, target: any }} e
 */
export function forRun({ type, code, target }) {
  if (type === "keyup") return true;
  if (target.closest?.(OWN_KEYS) || (target.id === SCRUBBER && SLIDER_KEYS.includes(code))) return false;
  return !FIELDS.includes(target.tagName) || target.getAttribute("type") === "range";
}
