// A fake DOM with what a view's patches and events touch: elements and text nodes in order, attributes,
// properties, listeners with bubbling, boxes, an active element and a resize observer. Not a browser:
// no layout (a box is whatever a test sets), no style. Of focus, what a dialog's tests need: `focus` and `showModal`
// move it, and a node taken out of the page loses it; nothing is inert.

const XHTML = "http://www.w3.org/1999/xhtml";

export class Node_ {
  constructor() {
    this.parentNode = null;
    this.childNodes = [];
    this.listeners = {};
    this.ownerDocument = null;
  }
  get isConnected() { return this.parentNode !== null; }
  appendChild(c) { return this.insertBefore(c, null); }
  insertBefore(c, before) {
    c.parentNode?.removeChild(c);
    const at = before ? this.childNodes.indexOf(before) : this.childNodes.length;
    if (at < 0) throw new Error("insertBefore: the reference node is no child");
    this.childNodes.splice(at, 0, c);
    c.parentNode = this;
    return c;
  }
  removeChild(c) {
    const at = this.childNodes.indexOf(c);
    if (at < 0) throw new Error("removeChild: not a child");
    this.childNodes.splice(at, 1);
    c.parentNode = null;
    const doc = c.ownerDocument;
    if (doc?.activeElement && c.contains(doc.activeElement)) doc.activeElement = null;
    return c;
  }
  remove() { this.parentNode?.removeChild(this); }
  contains(o) { for (let n = o; n; n = n.parentNode) if (n === this) return true; return false; }
  addEventListener(kind, f, opts) { (this.listeners[kind] ||= []).push({ f, once: !!(opts && opts.once) }); }
  /** Fires `kind` on this node, then up through its ancestors as a browser bubbles. */
  dispatch(kind, init = {}) {
    const ev = { type: kind, target: this, preventDefault() {}, ...init };
    for (let n = this; n; n = n.parentNode) {
      ev.currentTarget = n;
      for (const l of [...(n.listeners[kind] || [])]) {
        if (l.once) n.listeners[kind] = n.listeners[kind].filter((x) => x !== l);
        l.f(ev);
      }
    }
    return ev;
  }
}

export class Text_ extends Node_ {
  constructor(data) { super(); this.nodeType = 3; this.data = data; }
  get textContent() { return this.data; }
  set textContent(v) { this.data = String(v); }
}

const CONTROLS = new Set(["input", "textarea", "select", "button"]);

export class El_ extends Node_ {
  constructor(tag, ns = XHTML) {
    super();
    this.nodeType = 1;
    this.localName = tag;
    this.namespaceURI = ns;
    this.attrs = new Map();
    this.box = { left: 0, top: 0, width: 0, height: 0 };
    this.writes = [];
  }
  setAttribute(k, v) { this.attrs.set(k, String(v)); }
  removeAttribute(k) { this.attrs.delete(k); }
  getAttribute(k) { return this.attrs.get(k) ?? null; }
  hasAttribute(k) { return this.attrs.has(k); }
  get parentElement() { return this.parentNode?.nodeType === 1 ? this.parentNode : null; }
  get textContent() { return this.childNodes.map((c) => c.textContent).join(""); }
  set textContent(v) {
    for (const c of this.childNodes) c.parentNode = null;
    this.childNodes = [];
    if (v !== "") this.appendChild(new Text_(String(v)));
  }
  getBoundingClientRect() { return this.box; }
  querySelectorAll() { return []; }
  focus() { if (this.ownerDocument) this.ownerDocument.activeElement = this; }
  /** Opens the dialog and, as a browser does, gives the focus to the first control in it, else to itself. */
  showModal() {
    this.open = true;
    const first = (n) => n.childNodes.find((c) => CONTROLS.has(c.localName)) ?? n.childNodes.map((c) => (c.nodeType === 1 ? first(c) : undefined)).find(Boolean);
    (first(this) ?? this).focus();
  }
  /** What `input.type` reads: the attribute, as a browser reflects it. */
  get type() { return this.attrs.get("type") ?? ""; }
  set type(v) { this.attrs.set("type", String(v)); }
}

// `value` and `checked` are properties that record each write, so a test can see what was written
for (const p of ["value", "checked", "selected", "disabled", "open", "indeterminate"]) {
  Object.defineProperty(El_.prototype, p, {
    get() { return this[`_${p}`]; },
    set(v) { this[`_${p}`] = v; this.writes.push([p, v]); },
  });
}

/** The markup of a node: attributes sorted, text escaped, as `DomNode::markup` writes it in Rust. */
export function markup(n) {
  if (n.nodeType === 3) return n.data.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
  const attrs = [...n.attrs].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([k, v]) => ` ${k}="${v.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;")}"`).join("");
  return `<${n.localName}${attrs}>${n.childNodes.map(markup).join("")}</${n.localName}>`;
}

/** Installs a fake `document` (and no observer) and gives it back with a root element. */
export function installViewDom() {
  const doc = {
    activeElement: null,
    listeners: {},
    createElement: (t) => { const e = new El_(t); e.ownerDocument = doc; return e; },
    createElementNS: (ns, t) => { const e = new El_(t, ns); e.ownerDocument = doc; return e; },
    createTextNode: (d) => { const t = new Text_(d); t.ownerDocument = doc; return t; },
    addEventListener(k, f, opts) { (this.listeners[k] ||= []).push({ f, once: !!(opts && opts.once) }); },
    fire(k, init = {}) {
      const ev = { type: k, ...init };
      for (const l of [...(this.listeners[k] || [])]) {
        if (l.once) this.listeners[k] = this.listeners[k].filter((x) => x !== l);
        l.f(ev);
      }
    },
  };
  globalThis.document = doc;
  const root = doc.createElement("host");
  return { doc, root };
}
