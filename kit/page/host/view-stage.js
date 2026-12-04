// The views on the page (project/2026-11-29-view-contract-draft.md, "The host page"): the composed layout as DOM (tabs
// and splits in CSS, a stack as one box whose upper elements are placed by a transform from the frame edge), each
// placed view's custom element mounted once from its package's module, its `snapshot` set through the feed
// (view-feed.js), and its four events handed to the session for the view's own part. Thin: what a snapshot holds, what
// an event does and where a stacked view sits are the session's and the kit's; this only builds elements.
//
// Sizes come from the outside in (leaf WWgEfw): the box the layout fills has a size of its own, a split's cells share
// it by their fractions in either direction, and a framed view's slot (or a stack's box) is its frame's extent, as
// large as fits its cell. So a view never sizes itself, and nothing here measures. While a pointer is held on a view (or
// a stack) the extents it shows are kept (view-hold.js), so a drag's own previews never move what is under the pointer.

import { h, fill } from "./dom.js";
import { createViewFeed, placedViews, VIEW_EVENTS } from "./view-feed.js";
import { stackStyle, labelOf, frameSlotStyle, splitCellStyle, flipVars } from "./view-layout.js";
import { createPointerHold, inExtent, HELD_ATTR } from "./view-hold.js";
// defines <wb-view>, the kit's shell element, which a view that declares `render` is mounted in
import "../../view/shell.js";
// and <wb-panel>, which a view that declares `panel` is mounted in
import "../../view/panel-shell.js";
import { PANEL_TAG, AREA_ATTR } from "../../view/tag.js";

/** @typedef {import("../../workbench/types.js").ViewLeaf} ViewLeaf */
/** The box a view is fitted in (`fit`) and the element that says a release is still inside it (`marked`). @typedef {{ fit: any, marked: any }} Area */

// A page defines a custom element once, for as long as it lives. A workbench opened again gives an unchanged element's
// module its URL again (kit/core's load.js), so it runs once; a changed one is another module for a tag already
// defined, which the engine refuses, or which leaves the first definition if the module asks before it defines. What
// follows keeps which module defined each tag the page's views asked for, so either is said with what to do.

/** @type {WeakMap<object, { by: Map<string, string>, told: Set<string> }>} each element registry's */
const PAGES = new WeakMap();

const ONCE = "a page defines an element once";
const FIX = "load the page afresh to see this module's element (download the package first, if it was edited here)";

/**
 * One view's import of its element's module, watched: made before the import.
 * @param {{ get: (tag: string) => unknown }} registry  the page's `customElements`
 * @param {string} tag @param {string} url  the module's
 */
function watchElement(registry, tag, url) {
  const page = PAGES.get(registry) ?? { by: new Map(), told: new Set() };
  PAGES.set(registry, page);
  const free = !registry.get(tag);
  return {
    /**
     * The import succeeded: the warning to list when another module's definition of the tag is the one in force, once
     * for each such module. @param {string} what  the view and its module
     */
    loaded(what) {
      if (free && !page.by.has(tag) && registry.get(tag)) page.by.set(tag, url);
      const by = page.by.get(tag);
      if (by === undefined || by === url || page.told.has(`${tag} ${url}`)) return null;
      page.told.add(`${tag} ${url}`);
      return { code: "H015", severity: /** @type {const} */ ("warning"), message: `${what} is not the one this page defined <${tag}> from, and ${ONCE}, so the view keeps the first definition, however the module now reads`, fix: FIX };
    },
    /** The import failed: why and what to do, when the tag is defined from another module; else null. */
    taken: () => (registry.get(tag) && page.by.get(tag) !== url ? { why: `this page already defined <${tag}> from another module, and ${ONCE}`, fix: FIX } : null),
  };
}

/**
 * @param {{
 *   box: any,
 *   layout: any,
 *   session: any,
 *   moduleUrl: (leaf: ViewLeaf) => { url: string | null, why?: string },
 *   importModule: (url: string) => Promise<any>,
 *   listed: (refusals: Array<{ code: string, severity: "error" | "warning", message: string, fix?: string }>) => void,
 *   generated: (name: string) => any,
 *   tool?: (leaf: import("../../workbench/types.js").ToolLeaf) => any,
 *   live: () => boolean,
 * }} o  `box` the element the layout fills; `moduleUrl` a view's module as a URL the page can import; `generated` the
 *   host's own element for a generated view's name, or null when it has none to place; `tool` the place of a tool's view
 *   (tool-views.js), which is handed no snapshot of the run; `live` false once the session
 *   these views were made for is no longer the page's (its events then reach nothing)
 */
export function createViewStage(o) {
  const { box, layout, session } = o;
  const views = placedViews(layout);
  const keyOf = (/** @type {{ part: string, view: string }} */ v) => `${v.part}.view.${v.view}`;
  /** Each view's place, its element once its module defined it, the text shown in its stead while it has failed, and (outside a stack) the frame extent its slot was last sized from and how it asked to fit its cell; `shell` for one the kit draws from markup. `extent` is the one it is shown in, and `waiting` is true while it holds back a re-fit. @type {Map<string, { slot: any, el: any, text: any, stacked: boolean, sized: string, fit: string | undefined, shell: boolean, extent?: unknown, area?: Area, waiting: boolean }>} */
  const mounted = new Map();
  /** The host's elements this layout borrowed, each with where it came from. @type {Array<{ node: any, parent: any, next: any }>} */
  const borrowed = [];
  /** Each stack's box and layers and the box it is fitted in, with the records its placement was last planned for. @type {Array<{ node: any, box: any, fit: any, layers: any[], records: unknown[] | null }>} */
  const stacks = [];

  const feed = createViewFeed({
    session, views,
    report: (r) => o.listed([r]),
    ready: (v) => !!mounted.get(keyOf(v))?.el,
    deliver: (v, snapshot) => {
      const m = mounted.get(keyOf(v));
      if (!m?.el) return;
      const extent = snapshot.frame?.extent ?? null;
      const keeps = hold.holds(m.area?.fit) && m.extent !== undefined && JSON.stringify(extent) !== JSON.stringify(m.extent);
      if (keeps) holdBack(m); else m.extent = extent;
      size(m, m.extent);
      m.el.snapshot = keeps ? inExtent(snapshot, m.extent) : snapshot;
    },
  });
  const hold = createPointerHold({
    doc: box.ownerDocument,
    released: (fit) => {
      for (const v of views) { const m = mounted.get(keyOf(v)); if (m?.waiting && m.area?.fit === fit) { letGo(m); feed.again(v); } }
      // a stack held as planned is planned again too
      mark();
    },
  });

  /**
   * A view kept in the extent the pointer went down on: it may draw past its old box into the box it is fitted in, and
   * a release anywhere there is inside it (a drag that grows a view ends where the view is about to be).
   * @param {{ area?: Area, waiting: boolean }} m
   */
  function holdBack(m) {
    if (m.waiting || !m.area) return;
    m.waiting = true;
    m.area.marked.removeAttribute(AREA_ATTR);
    m.area.fit.setAttribute(AREA_ATTR, "");
    m.area.fit.setAttribute(HELD_ATTR, "");
  }
  /** @param {{ area?: Area, waiting: boolean }} m */
  function letGo(m) {
    if (!m.waiting || !m.area) return;
    m.waiting = false;
    m.area.fit.removeAttribute(AREA_ATTR);
    m.area.fit.removeAttribute(HELD_ATTR);
    m.area.marked.setAttribute(AREA_ATTR, "");
  }

  /** The CSS a sized box may carry, cleared when its frame has no extent. */
  const UNSIZED = { aspectRatio: "", width: "" };
  /**
   * Sizes a framed view's slot from its frame's extent, when the extent changed (a rebuild can move it): the extent's
   * shape, as large as fits the cell. A view in a stack is placed by the stack; a view with no frame fills its cell.
   * @param {{ slot: any, stacked: boolean, sized: string, fit: string | undefined }} m @param {any} extent
   */
  function size(m, extent) {
    if (m.stacked) return;
    const style = frameSlotStyle(extent, m.fit);
    const key = style ? `${style.aspectRatio}|${style.width}` : "";
    if (m.sized === key) return;
    m.sized = key;
    m.slot.classList.toggle("framed", !!style);
    Object.assign(m.slot.style, style ?? UNSIZED);
  }

  /**
   * A view's place: its element, mounted when its module has loaded. Outside a stack the slot sits in a box that
   * fills its cell and is the size container its frame's shape is fitted to (frameSlotStyle).
   * @param {ViewLeaf} leaf @param {boolean} stacked
   */
  function viewSlot(leaf, stacked) {
    // a release anywhere in this slot is inside the view (the whole cell, for one with no frame); a stack's views are
    // held by the whole stack instead
    const slot = h("div", { class: "view-slot", "data-view": keyOf(leaf), [AREA_ATTR]: !stacked }, h("span", { class: "dim" }, `loading ${leaf.label}…`));
    const entry = { slot, el: /** @type {any} */ (null), text: h("pre", { class: "textview" }), stacked, sized: "", fit: leaf.fit, shell: !!leaf.render, area: /** @type {Area | undefined} */ (undefined), waiting: false };
    mounted.set(keyOf(leaf), entry);
    slot.addEventListener("pointerdown", (/** @type {any} */ ev) => { if (entry.area) hold.press(ev, entry.area.fit); }, true);
    // a framed view that asked for its cell's width scrolls in its box (fit: "width"); every other is fitted whole
    const place = stacked ? slot : h("div", { class: leaf.fit === "width" ? "view-fit scroll" : "view-fit" }, slot);
    if (!stacked) entry.area = { fit: place, marked: slot };
    const { url, why } = o.moduleUrl(leaf);
    if (!url) { feed.fail(leaf, why ?? `has no module ${leaf.module} in its package`); return place; }
    // asked before the import: the page's own definition of the element may be another module's
    const element = !leaf.render && !leaf.panel && leaf.element ? watchElement(customElements, leaf.element, url) : null;
    o.importModule(url).then((/** @type {any} */ mod) => {
      const kept = element?.loaded(`${keyOf(leaf)}'s module, ${leaf.module},`);
      if (!o.live()) return;
      if (kept) o.listed([kept]);
      // a render view: the module's pure render function, in the kit's shell element (which speaks the same protocol)
      if (leaf.render && typeof mod?.render !== "function") { feed.fail(leaf, `has a render file, ${leaf.render}, that exports no render function`, "export function render(snapshot) { return `<markup>`; }"); update(); return; }
      // a panel view: the module's layout, in the kit's panel element (which speaks the same protocol)
      if (leaf.panel && typeof mod?.layout !== "function") { feed.fail(leaf, `has a panel file, ${leaf.panel}, that exports no layout function`, "export function layout(snapshot, ui) { return ui.col({}, <node>); }"); update(); return; }
      const tag = leaf.panel ? PANEL_TAG : /** @type {string} */ (leaf.element);
      if (!customElements.get(tag)) { feed.fail(leaf, `has a module, ${leaf.module}, that did not define <${tag}>`); return; }
      const el = /** @type {any} */ (document.createElement(tag));
      // before its render: a drag needs its Control's fields to know its targets
      if (leaf.render) { el.records = session.controlRecords(leaf.part); el.render = mod.render; }
      if (leaf.panel) el.layout = mod.layout;
      // the view's events, checked against the declarations for the view's own part: logged, or listed with the kit's code
      for (const type of VIEW_EVENTS) {
        el.addEventListener(type, (/** @type {any} */ ev) => {
          if (!o.live()) return;
          // a throw of the session's own is listed, never an uncaught error of the page
          try { o.listed(session.viewEvent(leaf.part, type, ev.detail, leaf.view)); } catch (e) { o.listed([{ code: "H015", severity: "error", message: `${keyOf(leaf)}'s ${type} threw in the host, and was dropped: ${e instanceof Error ? e.message : e}` }]); }
        });
      }
      // the load check refuses it (W005); this is for what only a later snapshot would send
      if (leaf.panel) el.addEventListener("wb-act", () => { if (o.live()) o.listed([{ code: "H018", severity: "error", message: `${keyOf(leaf)} acts, and it is a part's view: only a tool's view may`, fix: "send { control }, { param } or { edit }" }]); });
      entry.el = el;
      update();
    }).catch((e) => {
      if (!o.live()) return;
      const said = `has a module, ${leaf.module}, that did not load: ${e instanceof Error ? e.message : e}`;
      const taken = element?.taken();
      feed.fail(leaf, taken ? `${said} (${taken.why})` : said, taken?.fix);
      update();
    });
    return place;
  }

  /** A generated view's place: the host's own element for it, moved here until the layout goes. @param {string} name */
  function generatedSlot(name) {
    const node = o.generated(name);
    if (!node) return h("div", { class: "view-slot dim" }, `the generated ${name} view stays in its own column on this page`);
    borrowed.push({ node, parent: node.parentNode, next: node.nextSibling });
    return h("div", { class: "view-slot generated", "data-view": name }, node);
  }

  /** @param {any} node @param {boolean} [stacked]  whether the node is a view of a stack @returns {any} */
  function render(node, stacked = false) {
    if (node.kind === "view") return viewSlot(node, stacked);
    if (node.kind === "generated") return generatedSlot(node.name);
    if (node.kind === "tool") return o.tool ? o.tool(node) : h("div", { class: "view-slot dim" }, `this page places no tool: ${node.tool}.view.${node.view}`);
    if (node.kind === "split") {
      return h("div", { class: `view-split ${node.direction}` }, node.items.map((/** @type {any} */ item, /** @type {number} */ i) => { const cell = h("div", { class: "view-cell" }, render(item)); Object.assign(cell.style, splitCellStyle(node.fractions, i)); return cell; }));
    }
    if (node.kind === "tabs") {
      const panes = node.items.map((/** @type {any} */ item) => h("div", { class: "view-pane", role: "tabpanel" }, render(item)));
      /** @type {any[]} */
      const buttons = node.items.map((/** @type {any} */ item, /** @type {number} */ i) => h("button", { class: "view-tab", role: "tab", onclick: () => select(i) }, labelOf(item)));
      // the selected tab is the page's own state: not logged, not restored by a scrub
      const select = (/** @type {number} */ at) => { panes.forEach((/** @type {any} */ p, /** @type {number} */ i) => { p.hidden = i !== at; buttons[i].setAttribute("aria-selected", String(i === at)); }); };
      select(0);
      return h("div", { class: "view-tabs" }, h("div", { class: "view-tabbar", role: "tablist" }, buttons), panes);
    }
    // a stack: one box, the bottom view's frame; every other view over it, placed when the stack is planned
    // `data-hits` is the composed record's word for what the view takes of the pointer, which host.css acts on
    const layers = node.items.map((/** @type {any} */ item, /** @type {number} */ i) => h("div", { class: i === 0 ? "view-layer bottom" : "view-layer", "data-hits": item.hits }, render(item, true)));
    const stackBox = h("div", { class: "view-stack", [AREA_ATTR]: true }, layers);
    const fit = h("div", { class: "view-fit" }, stackBox);
    stacks.push({ node, box: stackBox, fit, layers, records: null });
    for (const item of node.items) { const m = mounted.get(keyOf(item)); if (m) m.area = { fit, marked: stackBox }; }
    return fit;
  }

  /** The stack failures said, so one that lasts through a drag's rebuilds is one diagnostic. */
  const saidStacks = new Set();
  /** Places each stack again when a record under it changed: the extents and the edges are the records'. */
  function placeStacks() {
    for (const s of stacks) {
      const records = s.node.items.map((/** @type {any} */ v) => session.recordOf(v.part));
      // under a held pointer a stack stays as planned: a layer moved by a new extent or edge would move what is under it
      if (s.records && (hold.holds(s.fit) || s.records.every((r, i) => r === records[i]))) continue;
      s.records = records;
      const plan = session.stack(s.node);
      if (!plan.ok) {
        const message = `the stack of ${s.node.items.map(keyOf).join(" and ")} cannot be placed, so only its bottom view is shown: ${plan.message}`;
        if (!saidStacks.has(message)) { saidStacks.add(message); o.listed([{ code: "H015", severity: "error", message }]); }
        s.layers.forEach((l, i) => { l.hidden = i > 0; });
        continue;
      }
      // the stack's box is its bottom view's frame extent, sized as a framed view's slot is
      Object.assign(s.box.style, frameSlotStyle(plan.box) ?? UNSIZED);
      s.layers.forEach((l, i) => {
        l.hidden = false;
        if (i === 0) return;
        Object.assign(l.style, stackStyle(plan.items[i]));
        // which axes the edge mirrors, for what must read upright (kit/view's shell flips its labels back by these)
        for (const [k, v] of Object.entries(flipVars(plan.items[i]))) l.style.setProperty(k, v);
      });
    }
  }

  /** The session's drops last seen: past it, a view's own drag is held over a run that moved. */
  let drops = session.drops;
  /** Sets each view's snapshot when its shown instant changed, and shows a failed view's part as its text. */
  function update() {
    if (!o.live()) return;
    if (session.drops !== drops) {
      drops = session.drops;
      // not the drag's doing: every view takes the new geometry at once, held pointer or not
      for (const v of views) { const m = mounted.get(keyOf(v)); if (!m) continue; letGo(m); m.extent = undefined; feed.again(v); }
      for (const s of stacks) s.records = null;
      // the view sends its cancel, which is logged where the run now stands
      // only the kit's shell has a drag to drop: a custom element's own `drop` is its own
      for (const m of mounted.values()) if (m.shell) session.keepingLater(() => m.el?.drop?.());
    }
    placeStacks();
    // an element is in the page before it is handed a snapshot; one that throws as it connects has failed
    for (const v of views) {
      const m = mounted.get(keyOf(v));
      if (!m?.el || feed.failed(v) || m.el.parentNode === m.slot) continue;
      try { fill(m.slot, m.el); } catch (e) { feed.fail(v, `threw when it was mounted: ${e instanceof Error ? e.message : e}`); }
    }
    feed.flush();
    for (const v of views) {
      const m = mounted.get(keyOf(v));
      if (!m || !feed.failed(v)) continue;
      m.text.textContent = feed.text(v);
      if (m.text.parentNode !== m.slot) fill(m.slot, m.text);
    }
  }

  /** Whether a flush is already asked for outside a display frame. */
  let asked = false;
  /** Something changed outside a frame: one flush on the next display frame. */
  function mark() { if (asked) return; asked = true; requestAnimationFrame(() => { asked = false; update(); }); }

  fill(box, render(layout));
  box.hidden = false;
  return {
    /** The display frame ended: at most one snapshot a view a frame. */
    frame: update,
    /** Something changed outside a frame (a step while paused, a scrub). */
    mark,
    /** Gives the host's borrowed elements back and empties the box. */
    destroy() {
      hold.destroy();
      for (const b of borrowed.reverse()) b.parent?.insertBefore(b.node, b.next?.parentNode === b.parent ? b.next : null);
      fill(box);
      box.hidden = true;
    },
  };
}
