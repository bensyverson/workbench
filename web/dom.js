// Applies the core's DOM patches by node id and forwards events from the nodes it was told to
// listen on. It knows nothing about what the nodes mean.
import { EVENT, MODS, OP, PATCH_ARGS, ROOT_NODE, encodeEvent } from "./abi.js";

const SVG_NS = "http://www.w3.org/2000/svg";

/** Properties a browser keeps apart from the attribute of the same name once the user has touched it. */
const LIVE_PROPS = new Set(["value", "selected", "checked"]);

/** Properties a `PROP` patch writes as booleans: its text is `true` or `false`. */
const BOOLEAN_PROPS = new Set(["checked", "selected", "disabled", "open", "indeterminate"]);

/** The properties a person's own change wins over: the control they are in keeps them (a browser fact). */
const THEIRS = new Set(["value", "checked"]);

/** The DOM event each pointer kind is, and the kinds that carry an element's value. */
const POINTER_EVENTS = /** @type {Map<number, string>} */ (new Map([
  [EVENT.POINTER_DOWN, "pointerdown"],
  [EVENT.POINTER_MOVE, "pointermove"],
  [EVENT.POINTER_UP, "pointerup"],
  [EVENT.POINTER_CANCEL, "pointercancel"],
]));

/**
 * @param {HTMLElement} root the element node id 0 names
 * @param {{ event: (node: number, kind: number, value: number) => void, mountEditor: (id: number, parent: HTMLElement) => void, view?: (event: Uint8Array) => void }} hooks
 *   `event`: a click or change on a node the chrome listens to, as three numbers. `view`: every other kind, as an encoded `wb_abi::Event` (`encodeEvent` in abi.js), the core's to read.
 */
export function createDom(root, hooks) {
  /** @type {Map<number, Node>} */
  const nodes = new Map([[ROOT_NODE, root]]);
  /** @type {Map<Node, number>} */
  const ids = new Map([[root, ROOT_NODE]]);
  /** The boxes pointer events are reported against, and the one observer that watches their size. @type {Set<Element>} */
  const boxes = new Set();
  /** @type {ResizeObserver | null} */
  let observer = null;
  /** Controls between their first `input` and their `change`: a range being dragged is not focused in every browser. @type {Set<Element>} */
  const live = new Set();
  /** What a patch would have written into a control the person is in, to write when they leave it. @type {Map<Element, Map<string, string>>} */
  const held = new Map();
  /** The kinds each event has already been forwarded as, so the nearest listener sends it and the ones around it do not. @type {WeakMap<object, Set<number>>} */
  const sent = new WeakMap();

  const need = (/** @type {number} */ id) => {
    const el = nodes.get(id);
    if (!el) throw new Error(`patch names node ${id}, which does not exist`);
    return el;
  };

  /** @param {Node} n @returns {Node[]} */
  const kidsOf = (n) => /** @type {any} */ (n).childNodes ?? /** @type {any} */ (n).children ?? [];

  /** Forgets the ids of the nodes inside `el` (and `el` itself when `self`). */
  const forget = (/** @type {Node} */ el, /** @type {boolean} */ self) => {
    for (const k of kidsOf(el)) forget(k, true);
    if (!self) return;
    const id = ids.get(el);
    if (id !== undefined && id !== ROOT_NODE) {
      nodes.delete(id);
      ids.delete(el);
    }
    if (boxes.delete(/** @type {Element} */ (el))) observer?.unobserve(/** @type {Element} */ (el));
    live.delete(/** @type {Element} */ (el));
    held.delete(/** @type {Element} */ (el));
  };

  const register = (/** @type {number} */ id, /** @type {Node} */ el) => {
    nodes.set(id, el);
    ids.set(el, id);
  };

  /** Puts `el` in `parent` before the child `before` names (0: last). */
  const place = (/** @type {number} */ parent, /** @type {Node} */ el, /** @type {number} */ before) => {
    const p = need(parent);
    if (before) p.insertBefore(el, need(before));
    else p.appendChild(el);
  };

  /** The id of the nearest node at or above `n` that the core made. @param {Node | null} n */
  const idOf = (n) => {
    for (let at = n; at; at = at.parentNode) {
      const id = ids.get(at);
      if (id !== undefined) return id;
    }
    return ROOT_NODE;
  };

  /** The box a point on `el` is reported in: the nearest marked one at or above it, else its own. */
  const boxOf = (/** @type {Element} */ el) => {
    for (let at = /** @type {Node | null} */ (el); at; at = at.parentNode) if (boxes.has(/** @type {Element} */ (at))) return /** @type {Element} */ (at);
    return el;
  };

  /** @param {any} ev */
  const modsOf = (ev) => (ev.shiftKey ? MODS.SHIFT : 0) | (ev.altKey ? MODS.ALT : 0) | (ev.ctrlKey ? MODS.CTRL : 0) | (ev.metaKey ? MODS.META : 0);

  /** A native control's value as text: a checkbox or radio's is whether it is checked. @param {any} el */
  const valueOf = (el) => (el.type === "checkbox" || el.type === "radio" ? String(!!el.checked) : String(el.value ?? ""));

  /** The control a person is in: focused, or between its first `input` and its `change`. @param {Element} el */
  const theirs = (el) => live.has(el) || (el.ownerDocument ?? globalThis.document)?.activeElement === el;

  /** @param {Element} el @param {string} name @param {string} value */
  const writeProp = (el, name, value) => {
    /** @type {any} */ (el)[name] = BOOLEAN_PROPS.has(name) ? value === "true" : value;
  };

  /** Writes a property, or holds it for when the person leaves the control they are in (a browser fact: writing it loses their caret and their typing). @param {Element} el @param {string} name @param {string} value */
  const setProp = (el, name, value) => {
    if (!(THEIRS.has(name) && theirs(el))) return writeProp(el, name, value);
    let pending = held.get(el);
    if (!pending) {
      held.set(el, (pending = new Map()));
      el.addEventListener("blur", () => release(el), { once: true });
    }
    pending.set(name, value);
  };

  /** The person left the control: what the page wanted in it is written now, even if no patch follows. @param {Element} el */
  const release = (el) => {
    live.delete(el);
    const pending = held.get(el);
    held.delete(el);
    if (pending) for (const [name, value] of pending) writeProp(el, name, value);
  };

  /** Sends one event to the core, once for the nearest listener. @param {Element} el @param {number} node @param {number} kind @param {any} ev @param {{ point?: boolean, value?: string }} [what] */
  const forward = (el, node, kind, ev, what = {}) => {
    // a node that was removed may still get an event, and its id may be another node's by now
    if (ids.get(el) !== node) return;
    const done = sent.get(ev) ?? sent.set(ev, new Set()).get(ev);
    if (done?.has(kind)) return;
    done?.add(kind);
    const out = { node, target: idOf(ev.target ?? el), kind, mods: modsOf(ev), pointer: ev.pointerId ?? 0, value: what.value };
    if (what.point) {
      const r = boxOf(el).getBoundingClientRect();
      Object.assign(out, { x: (ev.clientX ?? 0) - r.left, y: (ev.clientY ?? 0) - r.top, boxW: r.width, boxH: r.height });
    }
    hooks.view?.(encodeEvent(out));
  };

  /** Watches a marked box's size and reports it as it changes. @param {Element} el */
  const watch = (el) => {
    if (typeof ResizeObserver === "undefined") return;
    observer ??= new ResizeObserver((entries) => {
      for (const e of entries) {
        const id = ids.get(e.target);
        if (id !== undefined) hooks.view?.(encodeEvent({ node: id, target: id, kind: EVENT.RESIZE, boxW: e.contentRect.width, boxH: e.contentRect.height }));
      }
    });
    observer.observe(el);
  };

  /** @param {number} id @param {number} kind */
  const listen = (id, kind) => {
    const el = /** @type {Element} */ (need(id));
    if (kind === EVENT.CLICK) el.addEventListener("click", () => hooks.event(id, kind, 0));
    else if (kind === EVENT.CHANGE) {
      el.addEventListener("change", () => hooks.event(id, kind, /** @type {HTMLSelectElement} */ (el).selectedIndex));
    } else if (POINTER_EVENTS.has(kind)) {
      el.addEventListener(/** @type {string} */ (POINTER_EVENTS.get(kind)), (ev) => forward(el, id, kind, ev, { point: true }));
    } else if (kind === EVENT.ACTIVATE) {
      el.addEventListener("click", (ev) => forward(el, id, kind, ev, { point: true }));
    } else if (kind === EVENT.INPUT) {
      el.addEventListener("input", (ev) => {
        // a range input being dragged is not focused in every browser, so it is theirs from here to its change
        live.add(el);
        const end = () => release(el);
        el.addEventListener("change", end, { once: true });
        el.addEventListener("blur", end, { once: true });
        globalThis.document?.addEventListener("pointerup", end, { once: true, capture: true });
        forward(el, id, kind, ev, { value: valueOf(el) });
      });
    } else if (kind === EVENT.CHANGE_VALUE) {
      el.addEventListener("change", (ev) => forward(el, id, kind, ev, { value: valueOf(el) }));
    } else if (kind !== EVENT.RESIZE) throw new Error(`unknown event kind ${kind}`);
  };

  /** @param {import("./abi.js").Frame} f */
  function apply(f) {
    const p = f.patches;
    const s = f.str;
    for (let i = 0; i < p.length; ) {
      const op = p[i];
      const a = p.subarray(i + 1, i + 1 + PATCH_ARGS[op - 1]);
      i += 1 + PATCH_ARGS[op - 1];
      switch (op) {
        case OP.CREATE: {
          const tag = s(a[3], a[4]);
          const el = a[2] ? document.createElementNS(SVG_NS, tag) : document.createElement(tag);
          need(a[1]).appendChild(el);
          register(a[0], el);
          break;
        }
        case OP.CREATE_BEFORE: {
          const tag = s(a[4], a[5]);
          const el = a[3] ? document.createElementNS(SVG_NS, tag) : document.createElement(tag);
          place(a[1], el, a[2]);
          register(a[0], el);
          break;
        }
        case OP.TEXT_NODE: {
          const t = document.createTextNode(s(a[3], a[4]));
          place(a[1], t, a[2]);
          register(a[0], t);
          break;
        }
        case OP.MOVE:
          place(a[1], need(a[0]), a[2]);
          break;
        case OP.ATTR: {
          const el = /** @type {Element} */ (need(a[0]));
          const name = s(a[1], a[2]), value = s(a[3], a[4]);
          el.setAttribute(name, value);
          if (LIVE_PROPS.has(name)) setProp(el, name, name === "value" ? value : "true");
          break;
        }
        case OP.REMOVE_ATTR:
          /** @type {Element} */ (need(a[0])).removeAttribute(s(a[1], a[2]));
          break;
        case OP.PROP: {
          const el = /** @type {Element} */ (need(a[0]));
          const name = s(a[1], a[2]), value = s(a[3], a[4]);
          setProp(el, name, value);
          break;
        }
        case OP.TEXT:
          need(a[0]).textContent = s(a[1], a[2]);
          break;
        case OP.CLEAR: {
          const el = need(a[0]);
          forget(el, false);
          el.textContent = "";
          break;
        }
        case OP.REMOVE: {
          const el = need(a[0]);
          forget(el, true);
          /** @type {ChildNode} */ (el).remove();
          break;
        }
        case OP.LISTEN:
          listen(a[0], a[1]);
          break;
        case OP.MARK_BOX: {
          const el = /** @type {Element} */ (need(a[0]));
          if (!boxes.has(el)) {
            boxes.add(el);
            watch(el);
          }
          break;
        }
        case OP.EDITOR: {
          const host = document.createElement("div");
          need(a[1]).appendChild(host);
          register(a[0], host);
          hooks.mountEditor(a[0], host);
          break;
        }
        default:
          throw new Error(`unknown patch opcode ${op}`);
      }
    }
  }

  /** Forgets every node but the root, for a restarted core. */
  function reset() {
    for (const el of boxes) observer?.unobserve(el);
    boxes.clear();
    live.clear();
    held.clear();
    root.textContent = "";
    nodes.clear();
    ids.clear();
    nodes.set(ROOT_NODE, root);
    ids.set(root, ROOT_NODE);
  }

  return { apply, reset, count: () => nodes.size };
}

/**
 * The requests a frame carries, as plain records, for the caller to carry out.
 * @param {import("./abi.js").Frame} f
 * @returns {Array<{ kind: number, a: number, b: number, c: number, d: number, e: number }>}
 */
export function requestsOf(f) {
  const r = f.requests;
  const out = [];
  for (let i = 0; i + 5 < r.length; i += 6) out.push({ kind: r[i], a: r[i + 1], b: r[i + 2], c: r[i + 3], d: r[i + 4], e: r[i + 5] });
  return out;
}
