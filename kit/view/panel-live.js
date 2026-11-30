// A panel on a page: its `layout` called on each snapshot, solved for the element's size, drawn in place, and what a
// person presses or drags turned into the view events a render view's shell sends. The DOM comes in as `host` and
// `doc`, so Node tests drive it; panel-shell.js is the element that wires a real one to it.

import { ui, isPanelNode } from "../panel/ui.js";
import { solve } from "../panel/solve.js";
import { sendDetail, bindDetail, inputValue, clampInput } from "./gestures.js";
import { drawPanel } from "./panel-draw.js";
import { patchPanel, metaOf, follow } from "./panel-patch.js";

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
 * }} o  `host` the element drawn into, whose `clientWidth` and `clientHeight` are the cell; `send` dispatches a view
 *   event; `later` runs a function once the snapshot that answers a commit has been set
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
    /**
     * A click on `target`: the nearest box around it that does something decides.
     * @param {any} target @param {number} time  the DOM event's timeStamp
     */
    click(target, time) {
      // one no longer on the page does nothing
      let top = target;
      while (top && top !== host) top = top.parentNode;
      if (!top) return;
      for (let el = target; el !== host; el = el.parentNode) {
        // a slider sends by its own events, and its press is nobody else's
        if (el.localName === "input") return;
        const meta = metaOf(el);
        if (meta?.tab) { tabs.set(meta.tab.id, meta.tab.index); paint(); return; }
        if (!meta?.press && !meta?.off) continue;
        if (meta.press?.kind === "send") o.send(meta.press.event, structuredClone(sendDetail(meta.press, time)));
        return;
      }
    },
    /** A slider's `input` (preview) or `change` (commit). @param {any} el @param {"preview" | "commit"} phase @param {number} time */
    input(el, phase, time) {
      const g = metaOf(el)?.bind;
      if (g?.kind !== "bind") return;
      live = phase === "preview" ? el : null;
      o.send(g.event, structuredClone(bindDetail(g, clampInput(inputValue(el), el), phase, time)));
      if (phase === "commit") settle();
    },
    /** A box scrolled: its bar follows. */
    scrolled: follow,
    /** The pointer was let go or cancelled, wherever it was. */
    release: () => left(live),
    /** Focus left `el`. @param {any} el */
    focusout(el) { left(el); settle(); },
  };
}
