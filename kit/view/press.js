// What a click in a render view sends, given what its press began on. The browser clicks the element around two when a
// press moves from one to the other, and an update in place (patch.js) may give the element under the pointer another
// item while the button is down. So a click is held to the element pressed, and sends what was read there at the
// press, as a drag's handle is. No DOM: an element is only compared.

/** @typedef {Extract<import("./gestures.js").Gesture, { kind: "send" }>} Send */

/** One view's presses, one at a time. */
export function createPresses() {
  /** The press in flight: what it began on, null for nothing that sends; undefined with no press. @type {{ el: unknown, send: Send | null } | null | undefined} */
  let pressed;
  return {
    /** The primary button went down: `el` is the sending element at or around the target, and `send` what it sends. @param {unknown} el @param {Send | null} send */
    down(el, send) { pressed = el ? { el, send } : null; },
    /** The press ends with no click. */
    cancel() { pressed = undefined; },
    /**
     * What a click sends, or null. A key's click and `el.click()` have no press (`count` 0), and neither has one a
     * browser or a tool makes with none: each sends what the element sends now.
     * @param {unknown} el  the sending element at or around the click's target, or null @param {Send | null} send  what it sends now
     * @param {number} count  the DOM event's `detail` @returns {Send | null}
     */
    click(el, send, count) {
      if (!count) return send;
      const began = pressed;
      pressed = undefined;
      if (began === undefined) return send;
      return began !== null && began.el === el ? began.send : null;
    },
  };
}
