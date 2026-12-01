// What a click in a render view sends, given what its press began on. The browser clicks the element around two when a
// press moves from one to the other, and an update in place (patch.js) may give the element under the pointer another
// item while the button is down. So a click is held to the element pressed, and sends what was read there at the
// press, as a drag's handle is. A click on a label's words is also clicked again by the browser on the label's control,
// and one thing a person does sends once. No DOM of its own: it asks an event's target only what is around it.

/** @typedef {Extract<import("./gestures.js").Gesture, { kind: "send" }>} Send */
/**
 * A click the browser passes on: to which control, and whether that control says for itself what the person did.
 * @typedef {{ control: unknown, bound: boolean }} Passes
 */

/** What takes a click for itself inside a label, so that the label passes none on; and the label itself. */
const TAKES_CLICK = ["label", "a[href]", "button", "input", "select", "textarea", "summary", "details", "embed", "iframe", "audio[controls]", "video[controls]", "img[usemap]"].join(", ");

/**
 * The control the browser will click after a click on `target`, or null: `target` is in a label's own words, and the
 * label has a control that is not disabled.
 * @param {any} target @returns {any}
 */
export function passesTo(target) {
  const hit = target?.closest?.(TAKES_CLICK);
  const control = hit?.localName === "label" ? hit.control : null;
  return control && !control.contains(target) && !control.matches(":disabled") ? control : null;
}

/**
 * Which element a click on `target` is for, where a label may pass it on: the sender nearest the click wins. In a
 * label's words that is a sender between them and the label (or the label), else the label's control where that
 * sends, since the words stand for it, else `around`.
 * `control` is the control the browser will also click, or null. `cancel`: the click's default must be prevented, so
 * that a sender inside a label acts alone and the label's control stays as it was.
 * @param {any} target  the event's own @param {any} around  the sending element at or around it, or null
 * @param {(el: any) => boolean} sends  whether an element is itself one that sends on a click
 * @returns {{ el: any, control: any, cancel: boolean }}
 */
export function clickFor(target, around, sends) {
  const control = passesTo(target);
  if (!control) return { el: around, control: null, cancel: false };
  const label = target.closest(TAKES_CLICK);
  if (around === label) return { el: around, control, cancel: false };
  if (around && label.contains(around)) return { el: around, control: null, cancel: true };
  return { el: sends(control) ? control : around, control, cancel: false };
}

/**
 * One view's presses, one at a time.
 * @param {(fn: () => void) => void} [later]  runs once the browser is done with a click
 */
export function createPresses(later = (fn) => { setTimeout(fn); }) {
  /** The press in flight: what it began on, null for nothing that sends; undefined with no press. @type {{ el: unknown, send: Send | null } | null | undefined} */
  let pressed;
  /** The control whose click is the one a label passed on. @type {unknown} */
  let passed = null;
  /** @param {unknown} el @param {Send | null} send @param {number} count @returns {Send | null} */
  function held(el, send, count) {
    if (!count) return send;
    const began = pressed;
    pressed = undefined;
    if (began === undefined) return send;
    return began !== null && began.el === el ? began.send : null;
  }
  return {
    /** The primary button went down: `el` is the sending element at or around the target, and `send` what it sends. @param {unknown} el @param {Send | null} send */
    down(el, send) { pressed = el ? { el, send } : null; },
    /** The press ends with no click. */
    cancel() { pressed = undefined; },
    /**
     * What a click sends, or null. A key's click and `el.click()` have no press (`count` 0), and neither has one a
     * browser or a tool makes with none: each sends what the element sends now. A label's click that a sending element
     * decides also decides for the click then made on the label's control; with a `bound` control, whose `change` says
     * what happened, neither sends.
     * @param {unknown} el  the sending element at or around the click's target, or null @param {Send | null} send  what it sends now
     * @param {number} count  the DOM event's `detail` @param {unknown} [target]  the event's own @param {Passes | null} [passes]
     * @returns {Send | null}
     */
    click(el, send, count, target, passes) {
      if (passed !== null && passed === target) { passed = null; return null; }
      const g = held(el, send, count);
      if (!passes || !el) return g;
      passed = passes.control;
      later(() => { passed = null; });
      return passes.bound ? null : g;
    },
  };
}
