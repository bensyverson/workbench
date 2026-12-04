// While a pointer is held on a view, the page keeps the geometry the pointer went down on there: a drag's previews rebuild
// the part, a rebuild can move a frame's extent, and a view re-fitted under a still pointer turns it into a new value,
// which moves the extent again. This says when a pointer is held and what a held view is handed; view-stage.js keeps the
// slots. It goes by the pointer and not by the drag's events, so it covers a Grip, an input dragged inside a view and a
// custom element's own drag alike, and a view that never ends its drag cannot leave the page held.

/** On the box a view is fitted in, while that view holds back a re-fit (host.css lets it draw past its old box there). */
export const HELD_ATTR = "data-wb-held";

/**
 * A snapshot with its frame's extent replaced by the one the view is shown in, frozen as it was: its state, Grips and
 * reads are the moment's.
 * @param {any} snapshot  one with a frame @param {unknown} extent
 */
export const inExtent = (snapshot, extent) => Object.freeze({ ...snapshot, frame: Object.freeze({ ...snapshot.frame, extent }) });

/**
 * The boxes a pointer pressed in and still down holds. `press` hears each view's pointerdown, with the box the view is
 * fitted in; the rest is heard on the document, since a view's element may be gone, or may keep the event to itself, by
 * the time the pointer is let go.
 * @param {{ doc: any, released: (box: unknown) => void, later?: (fn: () => void) => void }} o  `released` once a box's
 *   last held pointer is gone; `later` runs a function after the event being dispatched has reached every listener
 */
export function createPointerHold({ doc, released, later = (fn) => { setTimeout(fn, 0); } }) {
  /** The pointers held on a view, each with its type and the box it was pressed in. @type {Map<number, { type: string, box: unknown }>} */
  const held = new Map();
  /** Those whose capture was lost and not yet taken over. @type {Set<number>} */
  const lost = new Set();
  /** The boxes held, until each is said to be released. @type {Set<unknown>} */
  const holding = new Set();
  const settle = () => {
    for (const box of holding) {
      if ([...held.values()].some((h) => h.box === box)) continue;
      holding.delete(box);
      released(box);
    }
  };
  // not at once: the view has still to read where the pointer was let go, in the geometry it was held in
  /** @param {any} ev */
  const up = (ev) => { if (held.delete(ev.pointerId)) later(settle); };
  /** @type {Array<[string, (ev: any) => void]>} */
  const listeners = [
    ["pointerup", up],
    ["pointercancel", up],
    // a pointer moving with no button down was let go where nothing heard it
    ["pointermove", (ev) => { if (ev.buttons === 0) up(ev); }],
    // a new press of a kind of pointer says the last one of that kind was let go
    ["pointerdown", (ev) => { if (ev.isPrimary === false) return; for (const [id, h] of held) if (h.type === ev.pointerType) up({ pointerId: id }); }],
    // a touch's capture passes from the handle to the view as its drag begins: only a capture nobody takes ends the hold
    ["lostpointercapture", (ev) => { if (!held.has(ev.pointerId)) return; lost.add(ev.pointerId); later(() => { if (lost.delete(ev.pointerId) && held.delete(ev.pointerId)) settle(); }); }],
    ["gotpointercapture", (ev) => { lost.delete(ev.pointerId); }],
  ];
  // in the capture phase, so a view that stops an event's way up cannot keep its release from being heard
  for (const [type, fn] of listeners) doc?.addEventListener?.(type, fn, true);
  return {
    /** @param {{ pointerId: number, pointerType: string }} ev  a pointerdown on a view  @param {unknown} box */
    press(ev, box) { held.set(ev.pointerId, { type: ev.pointerType, box }); holding.add(box); },
    /** True from a press in a box until `released` is called for it. @param {unknown} box */
    holds: (box) => holding.has(box),
    destroy() { for (const [type, fn] of listeners) doc?.removeEventListener?.(type, fn, true); held.clear(); holding.clear(); },
  };
}
