// The smallest element builder the panels use, and their update in place.

/** The properties `h` set on each element, which a patch cannot read back off it. @type {WeakMap<object, string[]>} */
const properties = new WeakMap();

/**
 * `h("div", { class: "a", onclick: fn, hidden: true }, child, "text", [more])`: attributes are set as properties for
 * `on…` handlers and `value`, `checked`, `disabled`, `hidden`; `class` and the rest as attributes. A `null`, `false` or
 * `undefined` child is skipped, an array is flattened.
 * @param {string} tag
 * @param {Record<string, any> | null} [attrs]
 * @param {...any} children
 * @returns {any}
 */
export function h(tag, attrs, ...children) {
  const el = /** @type {any} */ (document.createElement(tag));
  for (const [k, v] of Object.entries(attrs ?? {})) {
    if (v === null || v === undefined || v === false) continue;
    if (k.startsWith("on") || ["value", "checked", "disabled", "hidden", "textContent"].includes(k)) { el[k] = v; properties.set(el, [...(properties.get(el) ?? []), k]); }
    else el.setAttribute(k, v === true ? "" : String(v));
  }
  /** @param {any} c */
  const add = (c) => {
    if (c === null || c === undefined || c === false) return;
    if (Array.isArray(c)) c.forEach(add);
    else el.append(c instanceof Node ? c : document.createTextNode(String(c)));
  };
  children.forEach(add);
  return el;
}

/** Replaces an element's children. @param {any} el @param {...any} children */
export function fill(el, ...children) {
  el.replaceChildren();
  for (const c of children.flat()) if (c !== null && c !== undefined && c !== false) el.append(c instanceof Node ? c : document.createTextNode(String(c)));
  return el;
}

/**
 * Whether an element or text on the page can become `next` where it is. A canvas holds its own drawing, and a button
 * whose `data-act` differs does another thing: a press begun on it must not end on that.
 * @param {any} was @param {any} next
 */
const becomes = (was, next) => was.nodeType === next.nodeType && (next.nodeType === 3 || (was.tagName === next.tagName && next.tagName !== "CANVAS" && was.getAttribute("data-act") === next.getAttribute("data-act")));

/** @param {any} was @param {any} next */
function update(was, next) {
  if (next.nodeType === 3) { if (was.nodeValue !== next.nodeValue) was.nodeValue = next.nodeValue; return; }
  for (const k of was.getAttributeNames()) if (next.getAttribute(k) === null) was.removeAttribute(k);
  for (const k of next.getAttributeNames()) if (was.getAttribute(k) !== next.getAttribute(k)) was.setAttribute(k, next.getAttribute(k));
  const now = properties.get(next) ?? [];
  for (const k of properties.get(was) ?? []) if (!now.includes(k)) was[k] = k.startsWith("on") ? null : k === "value" || k === "textContent" ? "" : false;
  for (const k of now) if (was[k] !== next[k]) was[k] = next[k];
  properties.set(was, now);
  patch(was, Array.from(next.childNodes));
}

/** @param {any} parent @param {any[]} nodes */
function patch(parent, nodes) {
  nodes.forEach((next, i) => {
    const was = parent.childNodes[i];
    if (!was) parent.appendChild(next);
    else if (becomes(was, next)) update(was, next);
    else parent.replaceChild(next, was);
  });
  while (parent.childNodes.length > nodes.length) parent.removeChild(parent.childNodes[nodes.length]);
}

/**
 * `fill` for what is redrawn while a person can press it: the elements already there are updated in place, by position,
 * since one replaced between press and release gets no click (Safari). The children are fresh from `h`.
 * @param {any} el @param {...any} children
 */
export function refill(el, ...children) {
  patch(el, children.flat().filter((c) => c !== null && c !== undefined && c !== false).map((c) => (c instanceof Node ? c : document.createTextNode(String(c)))));
  return el;
}

/**
 * Sets an element's text, writing nothing when it is already that. A write replaces the text node even when the text is
 * the same, and Safari makes no click of a press that began on the replaced node: what a panel redraws every frame
 * must go through here when a person can press it. @param {{ textContent: string | null }} el @param {string} text
 */
export function setText(el, text) {
  if (el.textContent !== text) el.textContent = text;
}
