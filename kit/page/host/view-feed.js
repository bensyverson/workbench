// The views' feed (project/2026-11-29-view-contract-draft.md, "What a view receives"): each placed view is handed one
// frozen snapshot whenever the shown instant changes (a step committed, a scrub, a rebuild, a preview, a pause), and
// not otherwise; the host calls `flush` once a display frame. A view that throws never stops the run: it is listed
// once (H015) and its part is shown by its text until the next rebuild gives the element another chance (a view with no
// element, its module never loaded, has none to give one to and stays as text). No DOM here:
// the session and the delivery come in as functions, so Node tests drive it.

import { ELEMENT_EVENTS } from "./element-events.js";

/** The events a view may dispatch: element-events.js's three, and a Grip's drag. */
export const VIEW_EVENTS = Object.freeze([...ELEMENT_EVENTS, "wb-grip"]);

/** @typedef {import("../../workbench/types.js").ViewLeaf} ViewLeaf */
/** @typedef {{ part: string, view: string }} ViewRef */

/**
 * The views a layout places, in the tree's order.
 * @param {any} layout  the composed record's `layout`, or null @returns {ViewLeaf[]}
 */
export function placedViews(layout) {
  if (!layout) return [];
  if (layout.kind === "view") return [layout];
  return Array.isArray(layout.items) ? layout.items.flatMap(placedViews) : [];
}

/** @param {unknown} e */
const messageOf = (e) => (e instanceof Error ? e.message : String(e));
/** @param {ViewRef} v */
const keyOf = (v) => `${v.part}.view.${v.view}`;

/**
 * @param {{
 *   session: { viewInstant: (part: string) => unknown[], viewSnapshot: (part: string, view: string) => any, recordOf: (part: string) => unknown, partText: (part: string) => string },
 *   views: ViewRef[],
 *   deliver: (view: any, snapshot: any) => void,
 *   report: (refusal: { code: string, severity: "error" | "warning", message: string, fix?: string }) => void,
 *   ready?: (view: any) => boolean,
 * }} o  `deliver` sets the element's `snapshot` (a throw is the view's failure); `ready` is false while a view's
 *   element is not mounted yet, and it is then skipped, not failed
 */
export function createViewFeed(o) {
  const { session, views, deliver, report } = o;
  /** What each view was last handed a snapshot for (session.viewInstant). @type {Map<string, unknown[]>} */
  const last = new Map();
  /** Each failed view's record in force when it failed: it stays failed until the part is rebuilt. @type {Map<string, unknown>} */
  const failedAt = new Map();
  /** The failures said, so one that repeats on every rebuild of a drag is one diagnostic. */
  const said = new Set();

  /** What the element's author can do about a throw of the element's own. */
  const SETTER_FIX = "a view maps its snapshot to the page and decides nothing: make its snapshot setter total";
  /** @param {ViewRef} v @param {string} why @param {string} [fix] */
  function fail(v, why, fix = SETTER_FIX) {
    const k = keyOf(v);
    failedAt.set(k, session.recordOf(v.part));
    last.delete(k);
    const message = `${k} ${why}; part ${v.part} is shown by its text until its next rebuild, and the run goes on`;
    if (said.has(message)) return;
    said.add(message);
    report({ code: "H015", severity: "error", message, fix });
  }
  /** Whether a view has no element to hand a snapshot to (still loading, or its module never loaded). @param {ViewRef} v */
  const unmounted = (v) => !!o.ready && !o.ready(v);

  return {
    /** Hands each view its snapshot when its shown instant changed since the last one it was handed. */
    flush() {
      for (const v of views) {
        const k = keyOf(v);
        // a rebuild is another chance only for an element that exists: with none, the place goes on showing the text
        if (unmounted(v)) continue;
        if (failedAt.has(k)) {
          if (failedAt.get(k) === session.recordOf(v.part)) continue;
          failedAt.delete(k);
        }
        /** @type {unknown[]} */
        let now;
        let snapshot;
        // the session's own throw (something the snapshot is built from threw for this Program) is this view's failure, not the frame's
        try {
          now = session.viewInstant(v.part);
          const was = last.get(k);
          if (was && was.length === now.length && was.every((x, i) => x === now[i])) continue;
          snapshot = session.viewSnapshot(v.part, v.view);
        } catch (e) { fail(v, `could not be handed a snapshot: ${messageOf(e)}`, "see the message: something the snapshot is built from (the part's compiled UI, its Grips, its frames) threw for this Program"); continue; }
        if (!snapshot) continue;
        last.set(k, now);
        // a throw that says its own fix (a panel's) is listed with it
        try { deliver(v, snapshot); } catch (e) { fail(v, `threw when it was set a snapshot: ${messageOf(e)}`, /** @type {any} */ (e)?.fix); }
      }
    },
    /** Hands a view its snapshot at the next flush, changed or not: the host showed it something else. @param {ViewRef} v */
    again: (v) => { last.delete(keyOf(v)); },
    /** A failure the host found itself: a module that did not load, an element that is not defined. @param {ViewRef} v @param {string} why */
    fail,
    /** Whether a view failed and its part has not been rebuilt since, or it failed and has no element to try again with. @param {ViewRef} v */
    failed: (v) => failedAt.has(keyOf(v)) && (failedAt.get(keyOf(v)) === session.recordOf(v.part) || unmounted(v)),
    /** The text a failed view's place shows: its part's text view. @param {ViewRef} v */
    text: (v) => session.partText(v.part),
  };
}
