// A drag released outside its view is cancelled: Safari delivers no keys while a button is held, so Escape cannot be
// the only way out. Whether a release is outside is decided here for every kind of drag: a render view's wb-drag and
// Grips (shell.js) and the sliders of both elements. Only the release counts, so previews go on while the pointer is
// out. A custom element's own drag is its own.

import { DRAG_SLOP } from "./drag.js";
import { AREA_ATTR } from "./tag.js";

/** @typedef {{ x: number, y: number }} ClientPoint */

/**
 * What is left of a box after the scrolling and clipping elements from `from` up to `stop` have cut it.
 * @param {any} doc @param {{ left: number, top: number, right: number, bottom: number }} box @param {any} from @param {any} stop
 */
function clipped(doc, { left, top, right, bottom }, from, stop) {
  for (let el = from; el && el !== stop && el !== doc.documentElement; el = el.parentElement) {
    const style = doc.defaultView.getComputedStyle(el);
    const clipsX = style.overflowX !== "visible", clipsY = style.overflowY !== "visible";
    if (!clipsX && !clipsY) continue;
    const clip = el.getBoundingClientRect();
    if (clipsX) { left = Math.max(left, clip.left); right = Math.min(right, clip.right); }
    if (clipsY) { top = Math.max(top, clip.top); bottom = Math.min(bottom, clip.bottom); }
  }
  return { left, top, right, bottom };
}

/**
 * Whether a release is outside what a person sees of a view: its element's box, and the box of the nearest element a
 * host marked as holding it (AREA_ATTR: the whole stack for a stacked layer, the whole cell for a view with no frame),
 * each less what the scrolling or clipping elements around it and the window cut off. By geometry, not hit test: a stacked view takes no hits where it lets the
 * pointer through, and a handle that follows the pointer out would hit itself. A release within a click's travel of
 * the press is never outside, so a handle that overhangs its view still clicks.
 * @param {any} view  the view's element @param {ClientPoint} from  the press @param {ClientPoint} to  the release
 * @param {boolean} [overflow]  whether what the view draws outside its element's box is part of it: so for a view
 *   with no frame, whose markup the page lays out as written
 */
export function releasedOutside(view, from, to, overflow = false) {
  if (Math.hypot(to.x - from.x, to.y - from.y) < DRAG_SLOP) return false;
  const doc = view.ownerDocument;
  const box = view.getBoundingClientRect();
  let { left, top, right, bottom } = box;
  if (overflow) {
    // scroll sizes are layout pixels and the box is as drawn, so their ratio holds under a CSS scale
    if (view.offsetWidth > 0) right = left + box.width * Math.max(1, view.scrollWidth / view.offsetWidth);
    if (view.offsetHeight > 0) bottom = top + box.height * Math.max(1, view.scrollHeight / view.offsetHeight);
    // floats and positioned content give the element no height or scroll size of their own
    for (const el of view.querySelectorAll("*")) {
      const drawn = clipped(doc, el.getBoundingClientRect(), el.parentElement, view);
      if (drawn.right <= drawn.left || drawn.bottom <= drawn.top) continue;
      left = Math.min(left, drawn.left); right = Math.max(right, drawn.right);
      top = Math.min(top, drawn.top); bottom = Math.max(bottom, drawn.bottom);
    }
  }
  if (shows(doc, { left, top, right, bottom }, view.parentElement, to)) return false;
  let area = view.parentElement;
  while (area && !area.hasAttribute?.(AREA_ATTR)) area = area.parentElement;
  return !(area && shows(doc, area.getBoundingClientRect(), area.parentElement, to));
}

/**
 * Whether a point is in what shows of a box: less what the elements from `from` up and the window cut off.
 * @param {any} doc @param {{ left: number, top: number, right: number, bottom: number }} box @param {any} from @param {ClientPoint} at
 */
function shows(doc, box, from, at) {
  const { left, top, right, bottom } = clipped(doc, box, from, doc.body);
  return at.x >= Math.max(left, 0) && at.x < Math.min(right, doc.documentElement.clientWidth)
    && at.y >= Math.max(top, 0) && at.y < Math.min(bottom, doc.documentElement.clientHeight);
}

/** @param {{ clientX: number, clientY: number }} ev @returns {ClientPoint} */
const clientPoint = (ev) => ({ x: ev.clientX, y: ev.clientY });

/**
 * A slider's half of the cancel. A range input is dragged by the browser, which says `change` after `pointerup`
 * whatever happened: so a release outside puts its value back and drops what the browser still says of the gesture. The
 * caller sends the value put back as a preview, which undoes the previews before it, and no commit follows.
 *
 * Only the pointer holding the slider, or a new one of its type, ends the hold: `isPrimary` is per type, so a mouse or
 * pen beside a finger is primary too.
 * @param {{ outside: (from: ClientPoint, to: ClientPoint) => boolean, later: (fn: () => void) => void }} o
 *   `later` runs once the browser is done with the release
 */
export function createSliderDrag(o) {
  /** The slider held by a pointer, with its value before that press. @type {{ el: any, value: string, pointer: number, type: string, from: ClientPoint, sent: boolean } | null} */
  let held = null;
  /** The slider whose gesture was cancelled. @type {any} */
  let dropped = null;
  /** @param {any} ev */
  const otherType = (ev) => !!held && !!ev && ev.pointerType !== held.type;
  /** @param {any} ev */
  const heldByOther = (ev) => !!held && !!ev && ev.pointerId !== held.pointer;
  return {
    /** Whether a slider is held by a pointer other than the event's, which then says nothing of it. */
    heldByOther,
    /** A pointer went down on `el`, before the browser moved it. @param {any} el @param {any} [ev]  the pointerdown */
    down(el, ev) {
      if (otherType(ev)) return;
      dropped = null;
      held = ev?.button === 0 && el?.localName === "input" && el.type === "range" ? { el, value: el.value, pointer: ev.pointerId, type: ev.pointerType, from: clientPoint(ev), sent: false } : null;
    },
    /** An input is about to be sent from (its `input` or `change`): true when it must not be. @param {any} el */
    drops(el) {
      if (held && held.el === el) held.sent = true;
      return dropped === el;
    },
    /**
     * A pointer was let go: the slider to send as put back, when that cancels its drag.
     * @param {any} ev  the pointerup @returns {any}
     */
    up(ev) {
      const h = held;
      if (!h || ev.pointerId !== h.pointer) return null;
      held = null;
      if (!h.sent || !o.outside(h.from, clientPoint(ev))) return null;
      h.el.value = h.value;
      dropped = h.el;
      o.later(() => { dropped = null; });
      return h.el;
    },
    /** A primary pointer went down anywhere: one of the holder's type says the release was lost. @param {any} [ev]  the pointerdown */
    again(ev) { if (!otherType(ev)) held = null; },
    /** A pointer was cancelled: no release of it follows. @param {any} [ev]  the pointercancel */
    cancel(ev) { if (!heldByOther(ev)) held = null; },
  };
}
