// The shell's update in place. Setting a view's markup again on every snapshot would destroy focus, a caret, typed
// text and a handle mid-drag, so the page's nodes and the new tree (markup.js) are walked together, by position:
// text and attributes are patched, a node is replaced only where its tag differs, a longer list gains nodes at its end
// and a shorter one loses them there. No keys and no moves: a list that changes in its middle patches every later item
// to its neighbor's content, which is correct and costs only work, except that an input a person is in then shows
// another item's label beside it (kit/view's README, "What the patch does not do").
//
// A native control's `value` attribute is its value here (`checked` for a checkbox or a radio): the property is set
// to follow it, since a control a person has typed in ignores its attribute. The one exception is the control a
// person is in (`keep`): its value and checked state are theirs until they leave it.

import { attrName } from "./gestures.js";

const SVG = "http://www.w3.org/2000/svg";
const XHTML = "http://www.w3.org/1999/xhtml";

/** @typedef {import("./markup.js").MarkupNode} MarkupNode */
/**
 * @typedef {{
 *   doc: { createElementNS: (ns: string, tag: string) => any, createTextNode: (text: string) => any },
 *   keep?: (el: any) => boolean,
 * }} PatchOptions  `keep`: whether an element is the control a person is in (focused, or mid-gesture)
 */

/** The namespace an element is made in: SVG from an <svg> down, HTML again inside a foreignObject. @param {string} tag @param {any} parent */
const namespaceOf = (tag, parent) => (tag === "svg" ? SVG : parent.localName === "foreignObject" ? XHTML : parent.namespaceURI ?? XHTML);

/**
 * Makes `parent`'s children the tree's, in place where the shapes agree.
 * @param {any} parent  an element @param {Array<MarkupNode | string>} nodes @param {PatchOptions} o
 */
export function patch(parent, nodes, o) {
  nodes.forEach((n, i) => {
    const old = parent.childNodes[i] ?? null;
    if (typeof n === "string") {
      if (old?.nodeType === 3) { if (old.nodeValue !== n) old.nodeValue = n; } else place(parent, o.doc.createTextNode(n), old);
      return;
    }
    const ns = namespaceOf(n.tag, parent);
    if (old?.nodeType === 1 && old.localName === n.tag && old.namespaceURI === ns) { update(old, n, o); return; }
    const el = o.doc.createElementNS(ns, n.tag);
    // filled before it is placed, so the page never shows it half built
    update(el, n, o);
    place(parent, el, old);
  });
  while (parent.childNodes.length > nodes.length) parent.removeChild(parent.childNodes[parent.childNodes.length - 1]);
}

/** @param {any} parent @param {any} next @param {any} old */
function place(parent, next, old) {
  if (old) parent.replaceChild(next, old); else parent.appendChild(next);
}

/** @param {any} el @param {MarkupNode} n @param {PatchOptions} o */
function update(el, n, o) {
  // under the name the page holds (gestures.js): a gesture attribute is lower case on an SVG element too, where the
  // browser would keep `WB-PARAM` as written and the shell would never find it
  /** @type {Record<string, string>} */
  const attrs = {};
  for (const [k, v] of Object.entries(n.attrs)) attrs[attrName(k)] ??= v;
  for (const k of el.getAttributeNames()) if (!Object.hasOwn(attrs, k)) el.removeAttribute(k);
  for (const [k, v] of Object.entries(attrs)) if (el.getAttribute(k) !== v) el.setAttribute(k, v);
  patch(el, n.children, o);
  if (el.namespaceURI !== XHTML || o.keep?.(el)) return;
  // after the children, so a select's options exist before its value is chosen
  if (n.tag === "input" && (n.attrs.type === "checkbox" || n.attrs.type === "radio")) {
    const checked = Object.hasOwn(n.attrs, "checked");
    if (el.checked !== checked) el.checked = checked;
  } else if (n.tag === "input" || n.tag === "textarea" || (n.tag === "select" && Object.hasOwn(n.attrs, "value"))) {
    const value = n.attrs.value ?? "";
    if (el.value !== value) el.value = value;
  }
}
