// A panel's update in place: the page's elements and a new drawing (panel-draw.js) matched by identity, so an element
// keeps its scroll position, and a slider a person is moving stays under their hand, whatever is added or removed
// around it. A render view's patch (patch.js) goes by position, since markup names nothing; a panel's boxes do.

import { thumbHeight } from "./panel-draw.js";

/** @import { Item, Meta } from "./panel-draw.js" */
/**
 * @typedef {{
 *   doc: { createElementNS: (ns: string, tag: string) => any },
 *   held?: (el: any) => boolean,
 *   still?: boolean,
 * }} PanelPatchOptions  `held`: whether an element is the control a person is in; `still`: move no element (a drag is
 *   in flight, and a moved input may drop it)
 */

const XHTML = "http://www.w3.org/1999/xhtml";
/** What each element on the page was drawn as. @type {WeakMap<object, { item: Item }>} */
const drawn = new WeakMap();

/** What an element does, or undefined. @param {any} el @returns {Meta | undefined} */
export const metaOf = (el) => drawn.get(el)?.item.meta;

/**
 * Puts a scrolling box's bar where its scrolling is: in view, as far down the box as the view is down the content.
 * @param {any} el
 */
export function follow(el) {
  const scroll = metaOf(el)?.scroll;
  if (!scroll) return;
  const thumb = /** @type {any} */ (Array.from(el.childNodes).find((c) => metaOf(c)?.thumb));
  const item = thumb && drawn.get(thumb)?.item;
  if (!item) return;
  const { h, content } = scroll;
  const at = el.scrollTop || 0;
  thumb.setAttribute("style", `${item.css};top:${at + (at * (h - thumbHeight(h, content))) / (content - h)}px`);
}

/** @param {any} el @param {Item} item @param {PanelPatchOptions} o */
function update(el, item, o) {
  const was = drawn.get(el)?.item;
  drawn.set(el, { item });
  for (const k of Object.keys(was?.attrs ?? {})) if (!Object.hasOwn(item.attrs, k)) el.removeAttribute(k);
  for (const [k, v] of Object.entries(item.attrs)) if (el.getAttribute(k) !== v) el.setAttribute(k, v);
  if (was?.css !== item.css) el.setAttribute("style", item.css);
  if (item.text !== undefined) { if (was?.text !== item.text) el.textContent = item.text; return; }
  // after the attributes: a range input holds its value to the min, max and step it has
  if (item.value !== undefined && !o.held?.(el) && el.value !== item.value) el.value = item.value;
  patchPanel(el, item.children, o);
  follow(el);
}

/**
 * Makes `parent`'s children the drawing's.
 * @param {any} parent @param {Item[]} items @param {PanelPatchOptions} o
 */
export function patchPanel(parent, items, o) {
  const wanted = new Set(items.map((i) => i.key));
  /** @type {Map<string, any>} */
  const kept = new Map();
  for (const el of Array.from(parent.childNodes)) {
    const key = drawn.get(/** @type {any} */ (el))?.item.key;
    if (key === undefined || !wanted.has(key) || kept.has(key)) parent.removeChild(el); else kept.set(key, el);
  }
  items.forEach((item, at) => {
    let el = kept.get(item.key);
    const made = !el;
    if (made) el = o.doc.createElementNS(XHTML, item.tag);
    // filled before it is placed, so the page never shows it half built
    update(el, item, o);
    const there = parent.childNodes[at] ?? null;
    if (there !== el && (made || !o.still)) parent.insertBefore(el, there);
  });
}
