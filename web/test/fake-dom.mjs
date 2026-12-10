// A fake DOM with only what the page's modules touch, for the node tests. Not a browser: it
// has no layout, no events beyond what a test fires, and no IME.

export class El {
  constructor(tag = "div") {
    this.tag = tag;
    this.children = [];
    this.attrs = {};
    this.listeners = {};
    this.parent = null;
    this._text = "";
    this.style = {};
    this._value = "";
    this.selectionStart = 0;
    this.selectionEnd = 0;
    this.scrollTop = 0;
    this.scrollLeft = 0;
    this.clientHeight = 400;
    this.classList = { add: () => {} };
    this.clicked = 0;
  }
  /** A textarea's value: setting it normalizes newlines to LF, as the HTML spec says a browser does. */
  get value() { return this._value; }
  set value(v) { this._value = String(v).replace(/\r\n?/g, "\n"); }
  get parentElement() { return this.parent; }
  get isConnected() { return this.parent !== null; }
  appendChild(c) { c.parent = this; this.children.push(c); return c; }
  /** Puts `c` before `before` (null: last), taking it out of where it was: what the dock's MOVE and a node made before another do. */
  insertBefore(c, before) {
    c.remove();
    const at = before ? this.children.indexOf(before) : this.children.length;
    this.children.splice(at < 0 ? this.children.length : at, 0, c);
    c.parent = this;
    return c;
  }
  setAttribute(k, v) { this.attrs[k] = v; }
  getAttribute(k) { return this.attrs[k] ?? null; }
  removeAttribute(k) { delete this.attrs[k]; }
  addEventListener(k, f) { (this.listeners[k] ||= []).push(f); }
  set textContent(t) { this.children = []; this._text = t; }
  get textContent() { return this._text + this.children.map((c) => c.textContent).join(""); }
  contains(o) { for (let n = o; n; n = n.parent) if (n === this) return true; return false; }
  remove() { if (this.parent) this.parent.children = this.parent.children.filter((c) => c !== this); this.parent = null; }
  click() { this.clicked++; for (const f of this.listeners.click || []) f({}); }
  find(tag) { return this.children.flatMap((c) => (c.tag === tag ? [c] : [])).concat(this.children.flatMap((c) => c.find(tag))); }
  setSelectionRange(a, b) { this.selectionStart = a; this.selectionEnd = b; }
  setRangeText(t, a, b, mode) { this.value = this.value.slice(0, a) + t + this.value.slice(b); if (mode === "end") this.selectionStart = this.selectionEnd = a + t.length; }
  focus() {}
  /** The editor widget sets innerHTML to a layer and a textarea; give it those two. */
  set innerHTML(_) {
    const pre = new El("pre");
    const code = new El("code");
    pre.appendChild(code);
    this.layer = code;
    this.box = new El("textarea");
    this.children = [pre, this.box];
  }
  querySelector(sel) { return sel === "code" ? this.layer : this.box; }
}

/** Installs a fake `document` whose elements `byId` names. */
export function installDocument(byId = {}) {
  globalThis.document = {
    createElement: (t) => new El(t),
    createElementNS: (_ns, t) => new El(t),
    createTextNode: (data) => { const t = new El("#text"); t._text = String(data); return t; },
    getElementById: (id) => byId[id] ?? null,
    /** The loader page's plain-text document elements (`script[data-wb-doc]`): a test sets `plainDocs`. */
    plainDocs: [],
    querySelectorAll() { return this.plainDocs; },
    body: new El("body"),
    listeners: {},
    addEventListener(k, f) { (this.listeners[k] ||= []).push(f); },
    /** Fires a key at the document, as a key the page's own elements do not stop. */
    key(e) { const ev = { preventDefault() { ev.prevented = true; }, ...e }; for (const f of this.listeners.keydown || []) f(ev); return ev; },
  };
  // the tests' `window` is `globalThis`, which lacks what every window has
  /** @type {any} */ (globalThis).addEventListener ??= () => {};
  return globalThis.document;
}
