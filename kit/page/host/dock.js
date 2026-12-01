// The dock: the page's views in tiles with tab strips, which a person arranges (drag a tab to another tile's tabs, or to
// an edge of a tile to split it; drag or arrow a gutter to resize; close a view with its x and open it again from a
// tile's +). The arrangement is dock-model.js's data; this draws it and writes each change back. A view's element is
// made by the page, lives on as the same element wherever it is put, and is kept in `stash` while closed, so the page
// can look it up by id at any time.
//
// Each tile's body is the one box that scrolls its view. A view that scrolls itself (an editor, a chat log, a layout of
// views with a scrollbar of its own) says `scroll: "self"`: its tile body then does not scroll and the view fills it.

import { h } from "./dom.js";
import {
  activate, closeView, closedViews, deserialize, moveView, normalize, openViews, resize, splitWith, tilesOf, zoneOf, MIN_FRACTION,
} from "./dock-model.js";
import { clearStored, loadLayout, readStored, writeStored } from "./dock-store.js";

/** @import { DockLayout, DockNode, Tile, Split, Zone } from "./dock-model.js" */
/** @import { DockStorage } from "./dock-store.js" */

/**
 * A view the dock holds. `title` may be a function, read again at `refresh`; `badge` is a count shown on the tab.
 * @typedef {object} DockView
 * @property {string} id
 * @property {string | (() => string)} title
 * @property {any} el  the view's element, which the dock moves and never makes
 * @property {"body" | "self"} [scroll]  "body" (the default): the tile's body scrolls it; "self": it fills the tile
 * @property {string} [about]  one line in the + menu
 * @property {() => { text: string, bad?: boolean } | null} [badge]
 */

/** How far a pointer travels before a press on a tab is a drag, not a click. */
const DRAG_PX = 5;
/** What an arrow key on a gutter moves it by, as a share of its split; with Shift. */
const STEP = 0.02, BIG_STEP = 0.1;

/**
 * Moves a node to the end of a parent. A move that keeps a custom element connected (`moveBefore`, where the browser
 * has it) is used, so a view's element is not torn down and made again by a rearrangement around it.
 * @param {any} parent @param {any} node
 */
function put(parent, node) {
  if (node.parentNode === parent && parent.lastChild === node) return;
  if (node.isConnected && parent.isConnected && typeof parent.moveBefore === "function") {
    try { parent.moveBefore(node, null); return; } catch { /* a move the browser refuses is an append */ }
  }
  parent.append(node);
}

/**
 * @param {object} o
 * @param {any} o.root  the element the dock fills
 * @param {any} o.stash  where a closed view's element waits (hidden, in the document)
 * @param {DockView[]} o.views
 * @param {(known: string[]) => DockLayout} o.defaults  the arrangement before a person has made one, and after Reset layout
 * @param {DockStorage | null} [o.storage]
 * @param {string} [o.key]  what the arrangement is stored under
 * @param {{ matches: boolean, addEventListener: (type: "change", fn: () => void) => void } | null} [o.narrow]  a media query: while it matches, the views are one column
 */
export function createDock({ root, stash, views: given, defaults, storage = null, key = "workbench-dock", narrow = null }) {
  /** @type {DockView[]} */
  let views = [...given];
  const ids = () => views.map((v) => v.id);
  const byId = () => new Map(views.map((v) => [v.id, v]));
  const titleOf = (/** @type {DockView} */ v) => (typeof v.title === "function" ? v.title() : v.title);

  const fallback = () => normalize(defaults(ids()), ids());
  /** What was stored when the dock was made, which a view that arrives late (addView) is placed by. */
  let first = readStored(storage, key);
  let edited = false;
  /** @type {DockLayout} */
  let layout = loadLayout(storage, key, ids(), fallback());
  /** What the tree on the page was drawn from, in its shape alone. */
  let shape = "";
  /** The elements of the tree on the page. @type {Map<string, { tile: any, tabs: any, body: any }>} */
  let tileEls = new Map();
  /** @type {Map<string, any>} */
  let splitEls = new Map();
  /** What a tab being dragged carries, and the box that shows where it would land. @type {any} */
  let ghost = null;
  /** @type {any} */
  let mark = null;

  const save = () => { writeStored(storage, key, layout); };
  /** @param {DockLayout} next @param {{ save?: boolean }} [how] */
  function set(next, how = {}) {
    if (next === layout) return;
    layout = next;
    edited = true;
    if (how.save !== false) save();
    draw();
  }

  /** @param {DockNode | null} n @returns {string} */
  const shapeOf = (n) => (!n ? "-" : n.t === "tile" ? `t${n.id}[${n.views.join(",")}]` : `s${n.id}${n.dir}(${n.kids.map(shapeOf).join(" ")})`);

  /**
   * One + menu, closed views to open in `tileId` (null: the first tile, or a new one) and Reset layout.
   * @param {string | null} tileId @param {() => void} close
   */
  function menu(tileId, close) {
    const closed = closedViews(layout, ids());
    const items = closed.map((id) => {
      const v = /** @type {DockView} */ (byId().get(id));
      return h("button", { class: "dock-item", role: "menuitem", type: "button", onclick: () => { close(); set(moveView(layout, id, tileId ?? tilesOf(layout)[0]?.id ?? "", null, ids())); } },
        h("span", { class: "dock-item-title" }, titleOf(v)), v.about ? h("small", { class: "dim" }, v.about) : null);
    });
    return h("div", { class: "dock-menu", role: "menu" },
      items.length ? items : h("p", { class: "dim dock-menu-note" }, "Every view is open."),
      h("button", { class: "dock-item dock-reset", role: "menuitem", type: "button", onclick: () => { close(); reset(); } }, "Reset layout"));
  }

  /** A + button and its menu, which closes on a press elsewhere or Escape. @param {string | null} tileId */
  function plus(tileId) {
    const wrap = h("div", { class: "dock-plus-wrap" });
    const button = h("button", { class: "dock-plus", type: "button", title: "Open a view", "aria-label": "Open a view", "aria-haspopup": "menu", "aria-expanded": "false", onclick: () => toggle() });
    wrap.append(button);
    /** @type {any} */
    let open = null;
    const close = () => {
      open?.remove();
      open = null;
      button.setAttribute("aria-expanded", "false");
      removeEventListener("pointerdown", away, true);
      removeEventListener("keydown", esc, true);
    };
    /** @param {Event} e */
    const away = (e) => { if (!wrap.contains(/** @type {Node} */ (e.target))) close(); };
    /** @param {KeyboardEvent} e */
    const esc = (e) => { if (e.key === "Escape") { close(); button.focus(); } };
    function toggle() {
      if (open) { close(); return; }
      open = menu(tileId, close);
      wrap.append(open);
      button.setAttribute("aria-expanded", "true");
      addEventListener("pointerdown", away, true);
      addEventListener("keydown", esc, true);
      open.querySelector("button")?.focus();
    }
    return wrap;
  }

  function reset() {
    clearStored(storage, key);
    first = null;
    layout = fallback();
    edited = false;
    draw();
  }

  /** @param {DockView} v @param {Tile} t */
  function tabOf(v, t) {
    const badge = v.badge?.() ?? null;
    const label = h("button", {
      class: "dock-lbl", type: "button", role: "tab", "aria-selected": String(t.active === v.id), title: "Click to show; drag to move or split",
      onpointerdown: (/** @type {PointerEvent} */ e) => begin(e, v.id, t.id),
      onkeydown: (/** @type {KeyboardEvent} */ e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); set(activate(layout, t.id, v.id)); } },
    }, h("span", { class: "dock-title" }, titleOf(v)), h("span", { class: `dock-count${badge?.bad ? " bad" : ""}`, hidden: !badge?.text }, badge?.text ?? ""));
    const x = h("button", { class: "dock-x", type: "button", title: `Close ${titleOf(v)}`, "aria-label": `Close ${titleOf(v)}`, onclick: () => set(closeView(layout, v.id, ids())) }, "×");
    return h("div", { class: `dock-tab${t.active === v.id ? " on" : ""}`, "data-view": v.id }, label, x);
  }

  /** @param {Tile} t */
  function tileEl(t) {
    const all = byId();
    const tabs = h("div", { class: "dock-tabs", role: "tablist" }, t.views.map((id) => tabOf(/** @type {DockView} */ (all.get(id)), t)));
    const body = h("div", { class: "dock-body", role: "tabpanel" });
    for (const id of t.views) put(body, /** @type {DockView} */ (all.get(id)).el);
    const tile = h("section", { class: "dock-tile", "data-tile": t.id }, h("div", { class: "dock-strip" }, tabs, plus(t.id)), body);
    tileEls.set(t.id, { tile, tabs, body });
    return tile;
  }

  /** @param {DockNode} n @returns {any} */
  function nodeEl(n) {
    if (n.t === "tile") return tileEl(n);
    const el = h("div", { class: `dock-split ${n.dir}`, "data-split": n.id });
    n.kids.forEach((k, i) => {
      if (i) el.append(gutter(n, i - 1, el));
      el.append(h("div", { class: "dock-cell", "data-cell": `${n.id}:${i}` }, nodeEl(k)));
    });
    splitEls.set(n.id, el);
    return el;
  }

  /** The gutter after kid `i`: a pointer drag and the arrow keys resize through the model. @param {Split} n @param {number} i @param {any} box */
  function gutter(n, i, box) {
    const row = n.dir === "row";
    /** @param {number} to */
    const move = (to, save = true) => set(resize(layout, n.id, i, to), { save });
    const el = h("div", {
      class: `dock-gutter ${n.dir}`, role: "separator", tabindex: "0", "aria-orientation": row ? "vertical" : "horizontal", "data-gutter": `${n.id}:${i}`, title: "Drag, or use the arrow keys, to resize",
      onkeydown: (/** @type {KeyboardEvent} */ e) => {
        const sign = (row ? { ArrowLeft: -1, ArrowRight: 1 } : { ArrowUp: -1, ArrowDown: 1 })[/** @type {never} */ (e.key)] ?? 0;
        if (!sign) return;
        e.preventDefault();
        const now = current(n.id);
        if (now) move(now.sizes[i] + sign * (e.shiftKey ? BIG_STEP : STEP));
      },
      onpointerdown: (/** @type {PointerEvent} */ e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        const start = row ? e.clientX : e.clientY, now = current(n.id);
        const rect = box.getBoundingClientRect(), total = row ? rect.width : rect.height;
        if (!now || !(total > 0)) return;
        const base = now.sizes[i];
        document.body.classList.add(row ? "dock-resizing-x" : "dock-resizing-y");
        /** @param {PointerEvent} ev */
        const go = (ev) => move(base + ((row ? ev.clientX : ev.clientY) - start) / total, false);
        const up = () => {
          removeEventListener("pointermove", go);
          removeEventListener("pointerup", up);
          removeEventListener("pointercancel", up);
          document.body.classList.remove("dock-resizing-x", "dock-resizing-y");
          save();
        };
        addEventListener("pointermove", go);
        addEventListener("pointerup", up);
        addEventListener("pointercancel", up);
      },
    });
    return el;
  }

  /** @param {string} id @returns {Split | null} */
  const current = (id) => {
    /** @param {DockNode | null} n @returns {Split | null} */
    const find = (n) => (!n || n.t === "tile" ? null : n.id === id ? n : n.kids.map(find).find(Boolean) ?? null);
    return find(layout.root);
  };

  /** The sizes and the active tabs of the tree on the page, set in place: nothing is moved, so no view is disturbed. */
  function paint() {
    const all = byId();
    for (const t of tilesOf(layout)) {
      const e = tileEls.get(t.id);
      if (!e) continue;
      const active = all.get(/** @type {string} */ (t.active));
      e.body.setAttribute("data-scroll", active?.scroll ?? "body");
      for (const id of t.views) /** @type {DockView} */ (all.get(id)).el.hidden = id !== t.active;
      Array.from(e.tabs.children).forEach((/** @type {any} */ tab, i) => {
        const on = t.views[i] === t.active;
        tab.classList.toggle("on", on);
        tab.firstChild.setAttribute("aria-selected", String(on));
      });
    }
    /** @param {DockNode | null} n */
    const sizes = (n) => {
      if (!n || n.t === "tile") return;
      const el = splitEls.get(n.id);
      n.kids.forEach((k, i) => {
        el?.querySelector(`:scope > [data-cell="${n.id}:${i}"]`)?.style.setProperty("flex", `${n.sizes[i]} 1 0%`);
        const g = el?.querySelector(`:scope > [data-gutter="${n.id}:${i - 1}"]`);
        if (g && i) {
          g.setAttribute("aria-valuenow", String(Math.round(n.sizes[i - 1] * 100)));
          g.setAttribute("aria-valuemin", String(Math.round(MIN_FRACTION * 100)));
          g.setAttribute("aria-valuemax", String(Math.round((n.sizes[i - 1] + n.sizes[i] - MIN_FRACTION) * 100)));
        }
        sizes(k);
      });
    };
    sizes(layout.root);
  }

  /** One column of the open views, each with a title bar: the page scrolls. */
  function flat() {
    const all = byId();
    const sections = openViews(layout).map((id) => {
      const v = /** @type {DockView} */ (all.get(id));
      v.el.hidden = false;
      const section = h("section", { class: "dock-flat-view", "data-view": id },
        h("div", { class: "dock-flat-head" }, h("span", { class: "dock-title" }, titleOf(v)), h("button", { class: "dock-x", type: "button", "aria-label": `Close ${titleOf(v)}`, title: `Close ${titleOf(v)}`, onclick: () => set(closeView(layout, id, ids())) }, "×")));
      section.append(v.el);
      return section;
    });
    return h("div", { class: "dock-flat" }, sections, h("div", { class: "dock-flat-foot" }, plus(null)));
  }

  function draw() {
    const flatNow = !!narrow?.matches;
    const next = `${flatNow ? "flat" : "wide"}|${shapeOf(layout.root)}|${closedViews(layout, ids()).join(",")}|${ids().join(",")}`;
    root.classList.toggle("flat", flatNow);
    if (next !== shape) {
      shape = next;
      tileEls = new Map();
      splitEls = new Map();
      const tree = flatNow ? flat() : layout.root ? nodeEl(layout.root) : emptyTile();
      const open = new Set(openViews(layout));
      for (const v of views) if (!open.has(v.id)) { v.el.hidden = false; put(stash, v.el); }
      root.replaceChildren(tree);
    }
    if (!flatNow) paint();
  }

  /** What there is when every view is closed: a strip with the + to bring them back. */
  function emptyTile() {
    return h("section", { class: "dock-tile dock-empty" }, h("div", { class: "dock-strip" }, h("div", { class: "dock-tabs" }), plus(null)), h("div", { class: "dock-body" }, h("p", { class: "dim dock-menu-note" }, "No view is open: use + to open one.")));
  }

  // ---- dragging a tab ----
  /** @typedef {{ tile: string, zone: Zone | "tabs", index?: number, rect: { left: number, top: number, width: number, height: number }, label: string }} Target */

  /** Where a tab dropped at a point would go. @param {number} x @param {number} y @param {string} from @returns {Target | null} */
  function targetAt(x, y, from) {
    const hit = document.elementFromPoint(x, y);
    const tileElement = hit?.closest("[data-tile]");
    if (!hit || !tileElement) return null;
    const tile = /** @type {string} */ (tileElement.getAttribute("data-tile"));
    const strip = hit.closest(".dock-strip");
    if (strip) {
      const tabsEl = tileElement.querySelector(".dock-tabs");
      const items = Array.from(tabsEl?.querySelectorAll(".dock-tab") ?? []);
      let index = items.length, at = null;
      for (let i = 0; i < items.length; i += 1) {
        const r = items[i].getBoundingClientRect();
        if (x < r.left + r.width / 2) { index = i; at = r.left; break; }
      }
      const box = /** @type {any} */ (tabsEl).getBoundingClientRect();
      if (at === null) at = items.length ? items[items.length - 1].getBoundingClientRect().right : box.left + 4;
      return { tile, zone: "tabs", index, rect: { left: at - 1, top: box.top + 4, width: 2, height: box.height - 8 }, label: "move here" };
    }
    const r = /** @type {any} */ (tileElement.querySelector(".dock-body") ?? tileElement).getBoundingClientRect();
    if (!(r.width > 0) || !(r.height > 0)) return null;
    const zone = zoneOf((x - r.left) / r.width, (y - r.top) / r.height);
    if (zone === "center" && tile === from) return null;
    const half = { left: [0, 0, 0.5, 1], right: [0.5, 0, 0.5, 1], top: [0, 0, 1, 0.5], bottom: [0, 0.5, 1, 0.5], center: [0, 0, 1, 1] }[zone];
    return { tile, zone, rect: { left: r.left + r.width * half[0], top: r.top + r.height * half[1], width: r.width * half[2], height: r.height * half[3] }, label: zone === "center" ? "add as a tab" : `split ${zone}` };
  }

  /** @param {Target | null} t */
  function showTarget(t) {
    if (!t) { mark?.remove(); mark = null; return; }
    if (!mark) { mark = h("div", { class: "dock-drop" }); document.body.append(mark); }
    mark.className = `dock-drop${t.zone === "tabs" ? " tabs" : ""}`;
    mark.setAttribute("data-label", t.label);
    Object.assign(mark.style, { left: `${t.rect.left}px`, top: `${t.rect.top}px`, width: `${t.rect.width}px`, height: `${t.rect.height}px` });
  }

  /** A press on a tab: a click until the pointer has gone DRAG_PX, then a drag. @param {PointerEvent} e @param {string} view @param {string} from */
  function begin(e, view, from) {
    if (e.button !== 0 || narrow?.matches) return;
    const x0 = e.clientX, y0 = e.clientY;
    let moved = false;
    /** @param {PointerEvent} ev */
    const go = (ev) => {
      if (!moved && Math.hypot(ev.clientX - x0, ev.clientY - y0) < DRAG_PX) return;
      if (!moved) {
        moved = true;
        document.body.classList.add("dock-dragging");
        ghost = h("div", { class: "dock-ghost" }, titleOf(/** @type {DockView} */ (byId().get(view))));
        document.body.append(ghost);
      }
      ghost.style.left = `${ev.clientX + 8}px`;
      ghost.style.top = `${ev.clientY + 8}px`;
      showTarget(targetAt(ev.clientX, ev.clientY, from));
    };
    const stop = () => {
      removeEventListener("pointermove", go);
      removeEventListener("pointerup", up);
      removeEventListener("pointercancel", cancel);
      document.body.classList.remove("dock-dragging");
      ghost?.remove();
      ghost = null;
      showTarget(null);
    };
    /** @param {PointerEvent} ev */
    const up = (ev) => {
      const target = moved ? targetAt(ev.clientX, ev.clientY, from) : null;
      stop();
      if (!moved) set(activate(layout, from, view));
      else if (target) set(target.zone === "tabs" || target.zone === "center" ? moveView(layout, view, target.tile, target.index ?? null, ids()) : splitWith(layout, view, target.tile, target.zone, ids()));
    };
    const cancel = () => stop();
    addEventListener("pointermove", go);
    addEventListener("pointerup", up);
    addEventListener("pointercancel", cancel);
  }

  narrow?.addEventListener("change", () => draw());
  draw();

  return {
    /** The layout in force, for a test or a tool. */
    get layout() { return layout; },
    /** Titles and badges read again, in place. */
    refresh() {
      const all = byId();
      for (const t of tilesOf(layout)) {
        const e = tileEls.get(t.id);
        t.views.forEach((id, i) => {
          const v = /** @type {DockView} */ (all.get(id)), tab = e?.tabs.children[i];
          const badge = v.badge?.() ?? null;
          tab?.querySelector(".dock-title")?.replaceChildren(titleOf(v));
          const count = tab?.querySelector(".dock-count");
          if (count) { count.hidden = !badge?.text; count.textContent = badge?.text ?? ""; count.classList.toggle("bad", !!badge?.bad); }
        });
      }
      root.querySelectorAll(".dock-flat-view").forEach((/** @type {any} */ s) => {
        const v = all.get(s.getAttribute("data-view"));
        if (v) s.querySelector(".dock-title")?.replaceChildren(titleOf(v));
      });
    },
    /** A view that arrives after the dock is made (the request panel, where there is a `sample`): placed where a stored arrangement put it. @param {DockView} v */
    addView(v) {
      if (views.some((x) => x.id === v.id)) return;
      views = [...views, v];
      layout = edited ? normalize(layout, ids()) : deserialize(first, ids(), fallback());
      draw();
    },
    reset,
    /** @param {string} id */
    isOpen: (id) => openViews(layout).includes(id),
  };
}
