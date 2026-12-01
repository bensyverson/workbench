// A render view's drag (project/2026-11-30-view-drag-draft.md): what `wb-drag` sends and when. The record, the target
// under the pointer and the sends of one drag live here, with no DOM, so the shell, the render check and the fuzzer
// read one rule. The record is the Control's, which is its Event input's own: the kit knows none of its words.

import { parseSeam } from "../seam/index.js";
import { pageAttrs } from "./gestures.js";

/** @typedef {import("./gestures.js").DragGesture} Drag */
/** @typedef {import("./markup.js").MarkupNode} MarkupNode */
/** @typedef {{ min: number[], max: number[] }} Extent */
/** @typedef {{ fields: string[], required: string[] }} RecordSchema  a record Control's fields, and those with no default */
/**
 * The drag in flight, from its press: `last` is the last record sent, `outside` whether that said the pointer had left
 * every target. The drag itself is read at the press, so a snapshot that replaces the handle changes nothing.
 * @typedef {{ g: Drag, x: number, y: number, from: number[] | null, began: boolean, to: { x: number, y: number, time: number }, due: boolean, last: Record<string, unknown> | null, outside: boolean }} Held
 */

/** What the field `wb-phase` names is given. */
export const DRAG_PHASES = Object.freeze(/** @type {const} */ ({ preview: "preview", commit: "commit", cancel: "cancel", outside: "outside" }));
/** @typedef {keyof typeof DRAG_PHASES} DragPhase */

/** How far, in client pixels, the pointer moves before a press is a drag and no click. */
export const DRAG_SLOP = 3;

/**
 * The record fields of each `record` Control of a UI, from its seam.
 * @param {any} ui  kit/define's UI, or null @returns {Record<string, RecordSchema>}
 */
export function recordSchemas(ui) {
  /** @type {Record<string, RecordSchema>} */
  const out = {};
  for (const [name, c] of Object.entries(/** @type {Record<string, any>} */ (ui?.controls ?? {}))) {
    if (c?.kind !== "record") continue;
    const parsed = /** @type {any} */ (parseSeam(c.seam));
    const record = parsed.ok ? parsed.type.of : null;
    const fields = Object.keys(record?.fields ?? {});
    out[name] = { fields, required: fields.filter((f) => !Object.hasOwn(record.defaults ?? {}, f)) };
  }
  return out;
}

/** A value with its object keys sorted, as text. @param {unknown} v @returns {string} */
export const canonicalText = (v) => JSON.stringify(v, (_k, x) => (x !== null && typeof x === "object" && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort(([a], [b]) => (a < b ? -1 : 1))) : x));

/**
 * Whether a target is one for a record: every field its `wb-over` names is the record's. So two kinds of drag in one
 * view each find their own targets.
 * @param {Record<string, unknown>} over @param {RecordSchema | null | undefined} schema
 */
export const fits = (over, schema) => !schema || Object.keys(over).every((k) => schema.fields.includes(k));

/** The fields a drag fills itself. @param {Drag} g */
const ownFields = (g) => [...Object.keys(g.value), ...(g.point === null ? [] : [g.point]), ...(g.phase === null ? [] : [g.phase])];

/**
 * Whether a drag sends only over a target: its record has a field it does not fill that has no default, or, when it has
 * no point, that some target in the view gives. A drag with a point is otherwise complete wherever it is let go.
 * @param {Drag} g @param {RecordSchema | null | undefined} schema @param {Array<Record<string, unknown>>} overs  every `wb-over` of the view
 */
export function needsTarget(g, schema, overs) {
  const own = new Set(ownFields(g));
  const fitting = overs.filter((o) => fits(o, schema));
  const unfilled = (schema?.fields ?? fitting.flatMap((o) => Object.keys(o))).filter((f) => !own.has(f));
  return unfilled.some((f) => schema?.required.includes(f)) || (g.point === null && unfilled.some((f) => fitting.some((o) => Object.hasOwn(o, f))));
}

/**
 * The record sent: `wb-value`, the target's `wb-over`, the point, the phase.
 * @param {Drag} g @param {Record<string, unknown> | null} over @param {number[] | null} point @param {DragPhase} phase
 * @returns {Record<string, unknown>}
 */
export const dragRecord = (g, over, point, phase) => ({ ...g.value, ...over, ...(g.point !== null && point ? { [g.point]: point } : {}), ...(g.phase !== null ? { [g.phase]: phase } : {}) });

/**
 * The frame point a drag sends: the pointer's, or with `at` (the handle's `wb-from`, else its `wb-at`) that point
 * moved as far as the pointer has traveled since the press, so what is dragged does not jump to the pointer. Held
 * inside the frame.
 * @param {number[] | null} at @param {number[]} from  the pointer at the press @param {number[]} to  the pointer now
 * @param {Extent} extent
 */
export function framedPoint(at, from, to, extent) {
  return [0, 1].map((i) => {
    const x = at ? at[i] + (to[i] - from[i]) : to[i];
    return Math.min(Math.max(extent.min[i], extent.max[i]), Math.max(Math.min(extent.min[i], extent.max[i]), x));
  });
}

/** An element's `wb-over`, read, or null when it has none that is an object. @param {any} el @returns {Record<string, unknown> | null} */
function overOf(el) {
  const text = el.getAttribute?.("wb-over");
  if (typeof text !== "string") return null;
  try {
    const value = JSON.parse(text);
    return value !== null && typeof value === "object" && !Array.isArray(value) ? value : null;
  } catch { return null; }
}

/** Whether an element is the dragged thing: the same `wb-drag` and `wb-value`. @param {any} el @param {string} control @param {string} value */
function isDragged(el, control, value) {
  if (el.getAttribute?.("wb-drag") !== control) return false;
  try { return canonicalText(JSON.parse(el.getAttribute("wb-value") ?? "{}")) === value; } catch { return false; }
}

/**
 * The target under the pointer: of what is painted there, top first, the first element with a fitting `wb-over` at or
 * around each, alone. The dragged thing and what it holds are not looked under, so a preview that moves it under the
 * pointer hides no target.
 * @param {any[]} hits  the elements at the pointer, in paint order from the top @param {any} host  the view's element
 * @param {{ control: string, value: Record<string, unknown> }} drag @param {RecordSchema | null | undefined} schema
 * @returns {{ el: any, value: Record<string, unknown> } | null}
 */
export function targetUnder(hits, host, drag, schema) {
  const value = canonicalText(drag.value);
  for (const hit of hits) {
    const chain = [];
    let el = hit;
    for (; el && el !== host; el = el.parentNode) chain.push(el);
    if (el !== host || chain.some((x) => isDragged(x, drag.control, value))) continue;
    for (const x of chain) {
      const over = overOf(x);
      if (over && fits(over, schema)) return { el: x, value: over };
    }
  }
  return null;
}

/**
 * Every `wb-over` of a markup that a drag can find: what `targetUnder` can reach with no layout, which is each one not
 * on or inside the dragged thing.
 * @param {Array<MarkupNode | string>} nodes  as the page holds them (land.js), which lifts a `wb-at` element out of what holds it
 * @param {{ control: string, value: Record<string, unknown> }} drag
 * @returns {Array<Record<string, unknown>>}
 */
export function oversFor(nodes, drag) {
  const value = canonicalText(drag.value);
  return nodes.flatMap((node) => {
    if (typeof node === "string") return [];
    const { attrs } = pageAttrs(node);
    const el = { getAttribute: (/** @type {string} */ k) => attrs[k] ?? null };
    if (isDragged(el, drag.control, value)) return [];
    const over = overOf(el);
    return [...(over ? [over] : []), ...oversFor(node.children, drag)];
  });
}

/**
 * One view's drags, one at a time: the shell hands it the pointer, and it sends what the draft says.
 * @param {{
 *   send: (detail: { control: string, value: Record<string, unknown>, phase: "preview" | "commit", time?: number }) => void,
 *   schema: (control: string) => RecordSchema | null | undefined,
 *   overs: () => Array<Record<string, unknown>>,
 *   target: (x: number, y: number, drag: Drag) => Record<string, unknown> | null,
 *   point: (x: number, y: number) => number[] | null,
 *   extent: () => Extent | null | undefined,
 *   later: (fn: () => void) => void,
 * }} o  `overs` every `wb-over` in the view now; `target` the one under the pointer (targetUnder); `point` the pointer
 *   in the view's frame, not held inside it; `later` runs once, at the next display frame
 */
export function createDragger(o) {
  /** @type {Held | null} */
  let drag = null;
  /** Whether the click that follows is the drag's, and not a click. */
  let swallow = false;

  /** @param {Held} d @param {Record<string, unknown>} value @param {"preview" | "commit"} phase @param {number} [time] */
  const send = (d, value, phase, time) => o.send({ control: d.g.control, value, phase, ...(time === undefined ? {} : { time }) });

  /** The record for the pointer where it is, or null when the drag sends nothing there. @param {Held} d @param {DragPhase} phase */
  function recordNow(d, phase) {
    const over = o.target(d.to.x, d.to.y, d.g);
    if (!over && needsTarget(d.g, o.schema(d.g.control), o.overs())) return null;
    let point = null;
    if (d.g.point !== null) {
      const now = o.point(d.to.x, d.to.y), extent = o.extent();
      if (!now || !d.from || !extent) return null;
      point = framedPoint(d.g.from ?? d.g.at, d.from, now, extent);
    }
    return dragRecord(d.g, over, point, phase);
  }

  /** Marks a record with a phase, for a drag that asked for phases. @param {Drag} g @param {Record<string, unknown>} record @param {DragPhase} phase */
  const phased = (g, record, phase) => ({ ...record, [/** @type {string} */ (g.phase)]: phase });

  /** One frame's send of a drag with wb-phase: a preview when the record changed, or one `outside` as it leaves. */
  function flush() {
    const d = drag;
    if (!d || !d.due) return;
    d.due = false;
    const record = recordNow(d, "preview");
    if (!record) {
      if (!d.last || d.outside) return;
      d.outside = true;
      send(d, phased(d.g, d.last, "outside"), "preview", d.to.time);
      return;
    }
    if (!d.outside && d.last && canonicalText(d.last) === canonicalText(record)) return;
    d.last = record;
    d.outside = false;
    send(d, record, "preview", d.to.time);
  }

  return {
    /** The pointer went down on a handle. False while another drag is held. @param {Drag} g @param {{ x: number, y: number, time: number }} at */
    press(g, at) {
      if (drag) return false;
      swallow = false;
      drag = { g, x: at.x, y: at.y, from: g.point === null ? null : o.point(at.x, at.y), began: false, to: at, due: false, last: null, outside: false };
      return true;
    },
    /** The pointer moved. True on the move that begins the drag. @param {{ x: number, y: number, time: number }} at */
    move(at) {
      const d = drag;
      if (!d) return false;
      d.to = at;
      const begins = !d.began && Math.hypot(at.x - d.x, at.y - d.y) >= DRAG_SLOP;
      if (begins) d.began = swallow = true;
      if (d.began && d.g.phase !== null && !d.due) {
        d.due = true;
        o.later(flush);
      }
      return begins;
    },
    /** The pointer was let go: the commit, or, over no target for a drag that needs one, the cancel. @param {{ x: number, y: number, time: number }} at */
    release(at) {
      const d = drag;
      drag = null;
      if (!d || !d.began) return;
      d.to = at;
      const record = recordNow(d, "commit");
      if (record) send(d, record, "commit", at.time);
      else if (d.last) send(d, phased(d.g, d.last, "cancel"), "commit", at.time);
    },
    /** A release outside the view, Escape, a lost pointer, or the kit dropping the drag: a cancel follows every preview. @param {number} [time] */
    cancel(time) {
      const d = drag;
      drag = null;
      if (d?.last) send(d, phased(d.g, d.last, "cancel"), "commit", time);
    },
    /** Whether a press or a drag is held. */
    get held() { return drag !== null; },
    /** Whether a click is the end of a drag that began, and so no click. A key's click (no pointer: `detail` 0) never is. @param {number} detail  the DOM event's */
    swallows: (detail) => swallow && detail !== 0,
    /** A new press anywhere in the view: the last drag's click has come or never will. */
    reset() { if (!drag) swallow = false; },
  };
}
