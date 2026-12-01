// The dock's Views button and its menu: every view of the page, the open ones checked, a click on one opening or closing
// it, and Reset layout. It is a labeled icon (not a bare +), so a person who has closed a tab can see how to get it
// back. The dock decides what a choice does (dock-model.js's toggleView); this draws the button and the menu.

import { h } from "./dom.js";

const SVG = "http://www.w3.org/2000/svg";

/**
 * The icon: a window cut into panes, the same picture as the dock itself. Drawn in `currentColor`, so it follows the
 * theme.
 * @returns {any}
 */
export function viewsIcon() {
  const svg = document.createElementNS(SVG, "svg");
  for (const [k, v] of Object.entries({ viewBox: "0 0 16 16", width: "14", height: "14", fill: "none", stroke: "currentColor", "stroke-width": "1.4", "aria-hidden": "true", focusable: "false" })) svg.setAttribute(k, v);
  for (const d of ["M2 2.7h12v10.6H2z", "M6.4 2.7v10.6", "M6.4 7.6H14"]) {
    const path = document.createElementNS(SVG, "path");
    path.setAttribute("d", d);
    svg.append(path);
  }
  return svg;
}

/**
 * @typedef {object} ViewsMenuItem
 * @property {string} id
 * @property {string} title
 * @property {string} [about]  one line under the title
 * @property {boolean} open
 */

/**
 * The button and its menu, which closes on a press elsewhere or Escape.
 * @param {object} o
 * @param {() => ViewsMenuItem[]} o.items  read each time the menu opens
 * @param {(id: string) => void} o.toggle  open a closed view, close an open one
 * @param {() => void} o.reset
 * @param {"strip" | "body"} [o.where]  "strip": a tile's tab strip, the menu under the button's right edge; "body": the large button of an empty dock, the menu at its left edge
 */
export function viewsButton({ items, toggle, reset, where = "strip" }) {
  const wrap = h("div", { class: `dock-views-wrap ${where}` });
  const button = h("button", {
    class: "dock-views", type: "button", title: "Show or hide views", "aria-label": "Views: show or hide", "aria-haspopup": "menu", "aria-expanded": "false",
    onclick: () => flip(),
  }, viewsIcon(), h("span", { class: "dock-views-label" }, "Views"));
  wrap.append(button);
  /** @type {any} */
  let shown = null;
  const close = () => {
    shown?.remove();
    shown = null;
    button.setAttribute("aria-expanded", "false");
    removeEventListener("pointerdown", away, true);
    removeEventListener("keydown", esc, true);
  };
  /** @param {Event} e */
  const away = (e) => { if (!wrap.contains(/** @type {Node} */ (e.target))) close(); };
  /** @param {KeyboardEvent} e */
  const esc = (e) => { if (e.key === "Escape") { close(); button.focus(); } };
  function flip() {
    if (shown) { close(); return; }
    shown = h("div", { class: "dock-menu", role: "menu", "aria-label": "Views" },
      items().map((it) => h("button", {
        class: `dock-item${it.open ? " open" : ""}`, role: "menuitemcheckbox", "aria-checked": String(it.open), type: "button", onclick: () => { close(); toggle(it.id); },
      }, h("span", { class: "dock-check", "aria-hidden": "true" }, it.open ? "✓" : ""), h("span", { class: "dock-item-text" }, h("span", { class: "dock-item-title" }, it.title), it.about ? h("small", { class: "dim" }, it.about) : null))),
      h("button", { class: "dock-item dock-reset", role: "menuitem", type: "button", onclick: () => { close(); reset(); } }, h("span", { class: "dock-check", "aria-hidden": "true" }), "Reset layout"));
    wrap.append(shown);
    button.setAttribute("aria-expanded", "true");
    addEventListener("pointerdown", away, true);
    addEventListener("keydown", esc, true);
    shown.querySelector("button")?.focus();
  }
  return wrap;
}
