// A stand-in DOM for the patches' tests: only the members kit/view's patch.js and panel-patch.js use. It lives beside test/, not in it,
// since every file under a test/ folder runs as a test.

const XHTML = "http://www.w3.org/1999/xhtml";

/** A document that counts what it creates. */
export function fakeDocument() {
  /** @type {any} */
  const doc = {
    created: 0,
    createTextNode(/** @type {string} */ text) { doc.created++; return { nodeType: 3, nodeValue: text, ownerDocument: doc, parentNode: null, childNodes: [], outer() { return this.nodeValue; } }; },
    createElementNS(/** @type {string} */ ns, /** @type {string} */ tag) {
      doc.created++;
      /** @type {Map<string, string>} */
      const attrs = new Map();
      let value = "";
      /** @type {any} */
      const el = {
        nodeType: 1, namespaceURI: ns, localName: tag, ownerDocument: doc, parentNode: null, childNodes: /** @type {any[]} */ ([]), checked: false, writes: 0,
        get value() { return value; },
        set value(v) { el.writes++; value = String(v); },
        get textContent() { return el.childNodes.map((/** @type {any} */ c) => (c.nodeType === 3 ? c.nodeValue : c.textContent)).join(""); },
        // as a browser does it: every child is replaced by one new text node
        set textContent(v) {
          for (const c of el.childNodes) c.parentNode = null;
          el.childNodes.length = 0;
          if (v !== "") el.appendChild(doc.createTextNode(String(v)));
        },
        get type() { return attrs.get("type") ?? (tag === "input" ? "text" : tag); },
        get min() { return attrs.get("min") ?? ""; },
        get max() { return attrs.get("max") ?? ""; },
        insertBefore(/** @type {any} */ c, /** @type {any} */ before) {
          c.parentNode?.removeChild(c);
          el.childNodes.splice(before ? el.childNodes.indexOf(before) : el.childNodes.length, 0, c);
          c.parentNode = el;
          return c;
        },
        getAttributeNames: () => [...attrs.keys()],
        getAttribute: (/** @type {string} */ k) => attrs.get(k) ?? null,
        setAttribute: (/** @type {string} */ k, /** @type {string} */ v) => { attrs.set(k, String(v)); },
        removeAttribute: (/** @type {string} */ k) => { attrs.delete(k); },
        appendChild(/** @type {any} */ c) { c.parentNode = el; el.childNodes.push(c); return c; },
        removeChild(/** @type {any} */ c) { el.childNodes.splice(el.childNodes.indexOf(c), 1); c.parentNode = null; return c; },
        replaceChild(/** @type {any} */ next, /** @type {any} */ old) { el.childNodes[el.childNodes.indexOf(old)] = next; next.parentNode = el; old.parentNode = null; return old; },
        outer() { return `<${tag}${[...attrs].map(([k, v]) => ` ${k}="${v}"`).join("")}>${el.childNodes.map((/** @type {any} */ c) => c.outer()).join("")}</${tag}>`; },
      };
      return el;
    },
  };
  return doc;
}

export { XHTML };
