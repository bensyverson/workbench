// A panel on a page: its `layout` called on each snapshot, solved for the element's size, drawn in place, and what a
// person presses or drags turned into the view events a render view's shell sends. The DOM comes in as `host` and
// `doc`, so Node tests drive it; panel-shell.js is the element that wires a real one to it.

import { ui, isPanelNode } from "../panel/ui.js";
import { solve } from "../panel/solve.js";
import { sendDetail, bindDetail, inputValue, clampInput } from "./gestures.js";
import { drawPanel } from "./panel-draw.js";
import { patchPanel, metaOf } from "./panel-patch.js";
import { createSliderDrag } from "./release.js";

/** @import { PanelNode, Solved } from "../panel/panel.js" */

const LAYOUT_FIX = "layout is total: guard what may be empty and return one node that ui made for every snapshot";

/** @param {string} message @param {string} fix */
const failure = (message, fix) => Object.assign(new Error(message), { fix });

/**
 * @param {{
 *   host: any,
 *   doc: any,
 *   layout: (snapshot: any, builder: typeof ui) => unknown,
 *   send: (type: string, detail: Record<string, unknown>) => void,
 *   later: (fn: () => void) => void,
 *   outside?: (from: { x: number, y: number }, to: { x: number, y: number }) => boolean,
 * }} o  `host` the element drawn into, whose `clientWidth` and `clientHeight` are the cell; `send` dispatches a view
 *   event; `later` runs a function once the snapshot that answers a commit has been set; `outside` whether a release
 *   cancels a slider's drag (release.js's releasedOutside of the element)
 */
export function createPanelView(o) {
  const { host, doc } = o;
  /** The last sound layout's tree, or null. @type {PanelNode | null} */
  let node = null;
  /** The drawing on the page, to leave it alone when nothing changed. */
  let shown = "";
  /** The child each tabs box shows: the person's choice, which no snapshot changes. @type {Map<string, number>} */
  const tabs = new Map();
  /** The slider a person is moving: from its first input to its change, or to their letting go with none. @type {any} */
  let live = null;

  /** What the pointer's press in flight began on (`actorOf`), or undefined with none. @type {any} */
  let pressed;

  /**
   * The nearest element at or around `target` that takes a press: a slider (whose press is nobody else's), a tab's
   * label, a box with a send or a disabled one. Null for none.
   * @param {any} target
   */
  function actorOf(target) {
    for (let el = target; el && el !== host; el = el.parentNode) {
      const meta = metaOf(el);
      if (el.localName === "input" || meta?.tab || meta?.press || meta?.off) return el;
    }
    return null;
  }

  const size = () => ({ width: Math.max(0, host.clientWidth || 0), height: Math.max(0, host.clientHeight || 0) });

  /** @param {PanelNode} tree @returns {Solved} */
  function solved(tree) {
    const result = solve(tree, size());
    const [mistake] = result.diagnostics;
    if (mistake) throw failure(`its layout has a mistake at ${mistake.path}: ${mistake.code} ${mistake.message}`, mistake.fix);
    return result;
  }

  /** @param {Solved} [done] */
  function paint(done) {
    if (!node) return;
    const { width, height } = size();
    // not shown (a hidden tab): what is on the page stays, with its scroll positions, until it has a size
    if (!width && !height) return;
    const item = drawPanel((done ?? solved(node)).root, tabs);
    const next = JSON.stringify(item);
    if (next === shown) return;
    patchPanel(host, [item], { doc, held: (el) => el === live || el === doc.activeElement, still: live !== null });
    shown = next;
  }

  function clear() {
    node = null;
    shown = "";
    live = null;
    patchPanel(host, [], { doc });
  }

  /** Draws again from nothing remembered, so a control the person has left shows the snapshot's value. */
  const settle = () => o.later(() => { shown = ""; paint(); });

  /** A person let go of the slider they were moving, with no `change` to say so. @param {any} el */
  function left(el) {
    if (!el || el !== live) return;
    live = null;
    settle();
  }

  const sliders = createSliderDrag({ outside: (from, to) => !!o.outside?.(from, to), later: o.later });

  /** Sends a slider's value. @param {any} el @param {"preview" | "commit"} phase @param {number} time */
  function sendSlider(el, phase, time) {
    const g = metaOf(el)?.bind;
    if (g?.kind !== "bind") return false;
    o.send(g.event, structuredClone(bindDetail(g, clampInput(inputValue(el), el), phase, time)));
    return true;
  }

  return {
    /**
     * Lays out a snapshot and draws it. Throws (with a `fix`) for a layout that threw, returned no node or has a
     * mistake, leaving nothing drawn: the host shows the view as failed. @param {unknown} snapshot
     */
    snapshot(snapshot) {
      try {
        /** @type {unknown} */
        let next;
        try { next = o.layout(snapshot, ui); } catch (e) { throw failure(`its layout threw: ${e instanceof Error ? e.message : e}`, LAYOUT_FIX); }
        if (!isPanelNode(next)) throw failure(`its layout returned ${next === null ? "null" : Array.isArray(next) ? "an array" : typeof next === "undefined" ? "undefined" : `a ${typeof next}`}, not a ui node`, LAYOUT_FIX);
        // solved even with no size, so a mistake is said on the snapshot that made it
        const done = solved(next);
        node = next;
        paint(done);
      } catch (e) { clear(); throw e; }
    },
    /** The element's size changed. */
    resize: () => paint(),
    /** The primary pointer went down on `target`. @param {any} target @param {any} [ev]  the pointerdown */
    down(target, ev) { pressed = actorOf(target); sliders.down(target, ev); },
    /**
     * A click on `target`: the nearest box around it that does something decides. A pointer's click counts only for
     * what its press began on: the browser clicks the box around two elements when a press moves from one to the other.
     * @param {any} target @param {number} time  the DOM event's timeStamp
     * @param {number} [count]  the DOM event's `detail`: 0 for a click no pointer made (a key's)
     */
    click(target, time, count = 0) {
      const began = pressed;
      pressed = undefined;
      // one no longer on the page does nothing
      let top = target;
      while (top && top !== host) top = top.parentNode;
      if (!top) return;
      const el = actorOf(target);
      // a slider sends by its own events
      if (!el || el.localName === "input" || (count && began !== undefined && began !== el)) return;
      const meta = metaOf(el);
      if (meta?.tab) { tabs.set(meta.tab.id, meta.tab.index); paint(); return; }
      if (meta?.press?.kind === "send") {
        // a tool's act is not an input in the run's log, so it carries no phase or time
        const { event, name, value } = meta.press;
        o.send(event, structuredClone(/** @type {string} */ (event) === "wb-act" ? { act: name, with: value } : sendDetail(meta.press, time)));
      }
    },
    /** A slider's `input` (preview) or `change` (commit). @param {any} el @param {"preview" | "commit"} phase @param {number} time */
    input(el, phase, time) {
      if (sliders.drops(el) || !sendSlider(el, phase, time)) return;
      live = phase === "preview" ? el : null;
      if (phase === "commit") settle();
    },
    /**
     * A pointer was let go, wherever it was, or cancelled (its `pointercancel`, or no event). One that does not hold
     * a held slider changes nothing. Let go outside the view, a slider's drag is cancelled: its value from before the
     * press is sent as a preview, and no commit follows.
     * @param {any} [ev]  the pointerup or pointercancel
     */
    release(ev) {
      if (sliders.heldByOther(ev)) return;
      const cancelled = !ev || ev.type === "pointercancel";
      if (cancelled) sliders.cancel(ev);
      const putBack = cancelled ? null : sliders.up(ev);
      if (!putBack) { left(live); return; }
      live = null;
      sendSlider(putBack, "preview", ev.timeStamp);
      settle();
    },
    /** A primary pointer went down anywhere on the page: one of a held slider's type says its release was lost. @param {any} [ev]  the pointerdown */
    forget: (ev) => sliders.again(ev),
    /** Focus left `el`. @param {any} el */
    focusout(el) { left(el); settle(); },
  };
}
