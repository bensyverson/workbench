// Applies the core's DOM patches by node id and forwards events from the nodes it was told to
// listen on. It knows nothing about what the nodes mean.
import { CLEAR_MARK, ENTER_MARK, EVENT, GRIP_MARK, HELD_MARK, HOLD_MARK, KEY_MARK, KEY_MODS, MODS, OP, PATCH_ARGS, REVEAL_MARK, ROOT_NODE, SCROLL_MARK, STRIDE, VIEW_NODE_BASE, encodeEvent, encodeSeen, readKeyTable } from "./abi.js";


/** @typedef {{ left: number, top: number, right: number, bottom: number }} Box */

const SVG_NS = "http://www.w3.org/2000/svg";

/** Properties a browser keeps apart from the attribute of the same name once the user has touched it. */
const LIVE_PROPS = new Set(["value", "selected", "checked"]);

/** Properties a `PROP` patch writes as booleans: its text is `true` or `false`. */
const BOOLEAN_PROPS = new Set(["checked", "selected", "disabled", "open", "indeterminate"]);

/** The properties a person's own change wins over: the control they are in keeps them (a browser fact). */
const THEIRS = new Set(["value", "checked"]);

/** The two instances a key can go to: the editor core, and the run worker's live views. */
export const INSTANCE = Object.freeze({ CORE: 0, RUN: 1 });

/** How far an arrow key moves a separator, and with Shift, in the units of its `aria-valuenow` (percent of what it divides). */
const SEPARATOR_STEP = 1;
const SEPARATOR_BIG_STEP = 5;

/** The keys a range control takes for itself (a browser fact). */
const SLIDER_KEYS = new Set(["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End", "PageUp", "PageDown"]);

/** The `keyCode` a browser gives the key that an IME composition is handling. */
const IME_KEY_CODE = 229;

/** How near its end (in pixels) a scrolled box counts as at its end: layout rounds. */
const SCROLL_SLACK = 2;

/** The keys that press a focused button (a browser fact). */
const PRESS_KEYS = new Set(["Space", "Enter"]);

/** Elements that take typing: a key pressed in one is the person's, not a shortcut's. */
const TYPING_TAGS = new Set(["INPUT", "SELECT", "TEXTAREA"]);

/** The pointer events a record drag follows: they carry what is under the pointer. */
const DRAGGED = /** @type {Set<number>} */ (new Set([EVENT.POINTER_DOWN, EVENT.POINTER_MOVE, EVENT.POINTER_UP]));

/** The DOM event each pointer kind is, and the kinds that carry an element's value. */
const POINTER_EVENTS = /** @type {Map<number, string>} */ (new Map([
  [EVENT.POINTER_DOWN, "pointerdown"],
  [EVENT.POINTER_MOVE, "pointermove"],
  [EVENT.POINTER_UP, "pointerup"],
  [EVENT.POINTER_CANCEL, "pointercancel"],
]));

/**
 * A resize entry's content box in device pixels: the browser's own measure, else the CSS size times the page's ratio.
 * @param {ResizeObserverEntry} e
 * @returns {[number, number]}
 */
const deviceSize = (e) => {
  const box = e.devicePixelContentBoxSize?.[0];
  if (box) return [box.inlineSize, box.blockSize];
  const ratio = globalThis.devicePixelRatio || 1;
  return [Math.round(e.contentRect.width * ratio), Math.round(e.contentRect.height * ratio)];
};

/** @param {number} n @returns {string} */
const px = (n) => String(Math.round(n * 1e4) / 1e4);

/**
 * Places a uniform frame's lifted layers inside the fitted drawing. The core says the root's proportions (`wb-aspect`) and
 * each layer's place as fractions of the drawing (`wb-fx`, `wb-fy`; a canvas's `foreignObject` also `wb-fw`, `wb-fh`); the
 * drawing is the largest rectangle of those proportions that fits the box, centered, as the geometry's `meet` draws it. A
 * box with no size yet keeps the percents the core wrote. A stacked pane (`wb-fit` on the pane itself, `[wb.stack]`)
 * places its layer boxes the same way, in the `style` that positions them.
 * @param {Element} box a root or a stacked pane marked `wb-fit="uniform"`
 */
export function fitLayers(box) {
  const { width: w, height: h } = box.getBoundingClientRect();
  const fit = fitRect(w, h, Number(box.getAttribute("wb-aspect")));
  if (!fit) return;
  const [ox, oy, fitW, fitH] = fit;
  const at = (/** @type {Element} */ el, /** @type {string} */ k) => Number(el.getAttribute(k));
  for (const layer of Array.from(box.childNodes)) {
    const el = /** @type {Element} */ (layer);
    if (el.nodeType !== 1) continue;
    if (el.getAttribute("wb-layer") === "at") {
      if (el.hasAttribute("wb-fx")) {
        el.setAttribute("x", px(ox + at(el, "wb-fx") * fitW));
        el.setAttribute("y", px(oy + at(el, "wb-fy") * fitH));
      }
      for (const kid of Array.from(el.childNodes)) {
        const c = /** @type {Element} */ (kid);
        if (c.nodeType !== 1 || !c.hasAttribute("wb-fx")) continue;
        c.setAttribute("x", px(ox + at(c, "wb-fx") * fitW));
        c.setAttribute("y", px(oy + at(c, "wb-fy") * fitH));
        c.setAttribute("width", px(at(c, "wb-fw") * fitW));
        c.setAttribute("height", px(at(c, "wb-fh") * fitH));
      }
    } else if (el.hasAttribute("wb-fx")) {
      // a stacked layer's box: placed in the pane's style, the fractions of the drawing the core wrote
      el.setAttribute(
        "style",
        `left:${px(ox + at(el, "wb-fx") * fitW)}px;top:${px(oy + at(el, "wb-fy") * fitH)}px;` +
          `width:${px(at(el, "wb-fw") * fitW)}px;height:${px(at(el, "wb-fh") * fitH)}px`,
      );
    }
  }
}

/**
 * The fitted drawing of a `w` by `h` box at proportions `aspect`: the largest rectangle of those proportions that fits
 * the box, centered, as the geometry's `meet` draws it — its left, top, width and height in pixels — or `null` for a box
 * or a proportion with no size.
 * @param {number} w @param {number} h @param {number} aspect
 */
export function fitRect(w, h, aspect) {
  if (!(w > 0 && h > 0 && aspect > 0)) return null;
  const fitW = Math.min(w, h * aspect);
  const fitH = fitW / aspect;
  return [(w - fitW) / 2, (h - fitH) / 2, fitW, fitH];
}

/**
 * @param {HTMLElement} root the element node id 0 names
 * @param {{ event: (node: number, kind: number, value: number) => void, mountEditor: (id: number, parent: HTMLElement) => void, view?: (event: Uint8Array, seen?: Uint8Array, node?: number, kind?: number, replaces?: boolean) => void, key?: (instance: number, event: Uint8Array) => void, sealed?: (ev: any) => boolean, raised?: (el: any, show: () => void) => void }} hooks
 *   `raised`: the dialog `el` of the page's is to be opened, over whatever is: it calls `show`, which opens and focuses it.
 *   `sealed`: whether an event is a key's dialog's (web/secrets.js), so that nothing here acts on it.
 *   `key`: a key the page routes to an instance (`INSTANCE`) as an encoded `KEY_DOWN`, `KEY_UP` or `BLUR` event; see `setKeys`.
 *   `event`: a click or change on a node the chrome listens to, as three numbers. `view`: every other kind, as an encoded `wb_abi::Event` (`encodeEvent` in abi.js), the core's to read, and for a pointer-up the second argument is the page's viewport (`encodeSeen`), which the core judges a release off the page by; the third is the node the event came from, which says whose it is (the editor core's chrome or a live view's).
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
  /** The roots marked `wb-fit="uniform"`, whose lifted layers the page places (`fitLayers`). @type {Set<Element>} */
  const fits = new Set();
  /** Watches the size of each `wb-fit` element, so its layers are placed again when the page lays it out anew (a stacked pane is no marked box). @type {ResizeObserver | null} */
  let fitObserver = null;
  /** The nodes that listen to pointer moves: a drag's handle, which holds the pointer from its press to its release. @type {Set<Element>} */
  const draggable = new Set();
  /** The pointers captured by a handle and not yet let go, by id, with the handle's node id. @type {Map<number, { el: Element, id: number }>} */
  const captured = new Map();
  /** The presses a handle has already captured, so only the nearest one does. @type {WeakSet<object>} */
  const caught = new WeakSet();
  /** Whether the document's `lostpointercapture` listener is on. */
  let hearing = false;
  /** Controls between their first `input` and their `change`: a range being dragged is not focused in every browser. @type {Set<Element>} */
  const live = new Set();
  /** The boxes marked to keep their end in view (`SCROLL_MARK`). */
  const scrollers = new Set();
  /** What a patch would have written into a control the person is in, to write when they leave it. @type {Map<Element, Map<string, string>>} */
  const held = new Map();
  /** The kinds each event has already been forwarded as, so the nearest listener sends it and the ones around it do not. @type {WeakMap<object, Set<number>>} */
  const sent = new WeakMap();

  /** The held dialogs and their boxes already listened to. @type {WeakSet<Element>} */
  const heard = new WeakSet();
  /** The held dialogs' boxes whose end has been in view. @type {WeakSet<Element>} */
  const ended = new WeakSet();

  /** The last key table each instance published, by `INSTANCE`. @type {import("./abi.js").KeyEntry[][]} */
  const tables = [[], []];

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
    scrollers.delete(/** @type {Element} */ (el));
    if (fits.delete(/** @type {Element} */ (el))) fitObserver?.unobserve(/** @type {Element} */ (el));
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

  /** Moves an existing node, keeping its state (focus, scroll, a playing media element) where the browser can: `moveBefore`, else a plain insert. */
  const moveTo = (/** @type {number} */ parent, /** @type {Node} */ el, /** @type {number} */ before) => {
    const p = /** @type {any} */ (need(parent));
    const ref = before ? need(before) : null;
    // a move drops the capture of a handle in the moved subtree (a card dragged into another column is moved there by its
    // own preview), and a drag whose handle lost its pointer is a cancel: the page takes the pointer again at once
    const holding = [...captured].filter(([, c]) => c.el === el || /** @type {any} */ (el).contains?.(c.el));
    try {
      if (typeof p.moveBefore === "function") {
        try {
          p.moveBefore(el, ref);
          return;
        } catch { /* not movable in place (a node that is not connected): insert it */ }
      }
      p.insertBefore(el, ref);
    } finally {
      for (const [pointer, c] of holding) {
        try {
          if (c.el.isConnected) /** @type {any} */ (c.el).setPointerCapture?.(pointer);
        } catch {
          // the pointer is no longer active (released while the page moved the handle): the browser's own loss says so
        }
      }
    }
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

  /**
   * The ids of the core's elements painted at the pointer, top first (the browser's `elementsFromPoint`, a
   * browser fact the core cannot know): the `under` list of a pointer event, which a record drag reads to
   * find the target under the pointer.
   * @param {any} ev
   * @returns {number[]}
   */
  const underPointer = (ev) => {
    const doc = ev.target?.ownerDocument ?? globalThis.document;
    if (typeof doc?.elementsFromPoint !== "function") return [];
    /** @type {number[]} */
    const out = [];
    for (const el of doc.elementsFromPoint(ev.clientX ?? 0, ev.clientY ?? 0)) {
      const id = ids.get(el);
      if (id !== undefined && out[out.length - 1] !== id) out.push(id);
    }
    return out;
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
    const out = { node, target: idOf(ev.target ?? el), kind, mods: modsOf(ev), pointer: ev.pointerId ?? 0, value: what.value, under: DRAGGED.has(kind) ? underPointer(ev) : [] };
    if (what.point) {
      const r = boxOf(el).getBoundingClientRect();
      Object.assign(out, { x: (ev.clientX ?? 0) - r.left, y: (ev.clientY ?? 0) - r.top, boxW: r.width, boxH: r.height });
    }
    // a newer value of a range's input, or of a Grip's pointer, is the whole state of its gesture: it replaces an older one the core has not begun on
    const replaces = kind === EVENT.INPUT || (kind === EVENT.POINTER_MOVE && !!el.hasAttribute?.(GRIP_MARK.ATTR));
    hooks.view?.(encodeEvent(out), kind === EVENT.POINTER_UP && what.point ? seenAt(node) : undefined, node, kind, replaces);
  };

  /** The page's viewport in the space of the box node `node` reports in, for the core to judge a release off the page by (`wb_abi::Seen`). @param {number} node @returns {Uint8Array | undefined} */
  const seenAt = (node) => {
    const viewport = viewportOf(node);
    return viewport ? encodeSeen({ viewport }) : undefined;
  };

  /** Watches a marked box's size and reports it as it changes. @param {Element} el */
  const watch = (el) => {
    if (typeof ResizeObserver === "undefined") return;
    observer ??= new ResizeObserver((entries) => {
      for (const e of entries) {
        if (fits.has(e.target)) fitLayers(e.target);
        const id = ids.get(e.target);
        if (id === undefined) continue;
        // a canvas is drawn on a grid of device pixels, so that is the size it reports (the core draws that many)
        const device = String(e.target?.localName ?? "") === "canvas";
        const [boxW, boxH] = device ? deviceSize(e) : [e.contentRect.width, e.contentRect.height];
        hooks.view?.(encodeEvent({ node: id, target: id, kind: EVENT.RESIZE, boxW, boxH }), undefined, id, EVENT.RESIZE, true);
      }
    });
    observer.observe(el);
  };

  /** A pointer let go: it no longer holds its handle, and a Grip's handle is no longer held. @param {number} pointer */
  const unhold = (pointer) => {
    captured.get(pointer)?.el.removeAttribute?.(GRIP_MARK.HELD);
    captured.delete(pointer);
  };

  /**
   * A press on a drag's handle or a hold element holds the pointer there until it is let go, so the moves and the release
   * are heard wherever the pointer is. A capture lost with no release (the handle was removed, the browser took the
   * pointer) is a cancel.
   * @param {Element} el @param {number} id @param {any} ev
   */
  const capture = (el, id, ev) => {
    try {
      /** @type {any} */ (el).setPointerCapture?.(ev.pointerId);
    } catch {
      return; // not an active pointer (a synthetic one): the drag lasts while the pointer is over the handle
    }
    captured.set(ev.pointerId, { el, id });
    if (el.hasAttribute?.(GRIP_MARK.ATTR)) el.setAttribute(GRIP_MARK.HELD, "");
    if (hearing) return;
    // a handle removed under its pointer loses the capture at the document, not at itself (and the event bubbles there
    // from a handle still in the page), so the document is where it is heard
    const doc = el.ownerDocument ?? globalThis.document;
    if (!doc) return;
    hearing = true;
    // Escape, a window that loses focus and a tab that is hidden let go of every held place the pointers hold: a hold
    // (`[gesture.hold]`, the core takes its cancel as the up, there is no cancel of a note) and a drag's handle
    // (`[gesture.release]`, whose cancel puts the drag's preview back). The browser may never send the release.
    /** @param {any} why the event that ended the held places */
    const letGoOfHeld = (why) => {
      for (const [pointer, held] of [...captured]) {
        unhold(pointer);
        try {
          /** @type {any} */ (held.el).releasePointerCapture?.(pointer);
        } catch {
          // a pointer the browser already let go
        }
        const out = { node: held.id, target: held.id, kind: EVENT.POINTER_CANCEL, mods: modsOf(why), pointer, value: undefined };
        hooks.view?.(encodeEvent(out), undefined, held.id, EVENT.POINTER_CANCEL);
      }
    };
    doc.addEventListener("keydown", (/** @type {any} */ key) => {
      if (key.key === "Escape" && !hooks.sealed?.(key)) letGoOfHeld(key);
    });
    (doc.defaultView ?? /** @type {any} */ (globalThis).window)?.addEventListener?.("blur", (/** @type {any} */ why) => letGoOfHeld(why ?? {}));
    doc.addEventListener("visibilitychange", () => {
      if (doc.visibilityState === "hidden") letGoOfHeld({});
    });
    doc.addEventListener("lostpointercapture", (/** @type {any} */ lost) => {
      const held = captured.get(lost.pointerId);
      if (!held) return;
      // the loss a page's own move of the handle caused, reported after the handle took its pointer again (`moveTo`)
      if (held.el.isConnected && /** @type {any} */ (held.el).hasPointerCapture?.(lost.pointerId)) return;
      unhold(lost.pointerId);
      if (ids.get(held.el) === held.id) return forward(held.el, held.id, EVENT.POINTER_CANCEL, lost, { point: true });
      // removed mid-drag: its box is gone, so the cancel carries no point
      const out = { node: held.id, target: held.id, kind: EVENT.POINTER_CANCEL, mods: modsOf(lost), pointer: lost.pointerId ?? 0, value: undefined };
      hooks.view?.(encodeEvent(out), undefined, held.id, EVENT.POINTER_CANCEL);
    });
  };

  /**
   * The page's viewport as a box in the pointer's own space (pixels from the top left of the box node `id` reports pointer
   * events in): the document's visible area, the artifact's frame when embedded. A release is off the page when it lands
   * outside it (`[gesture.release]`). Null when the node is gone or the document reports no size, and the release is then
   * the core's to commit.
   * @param {number} id
   * @returns {Box | null}
   */
  const viewportOf = (id) => {
    const node = nodes.get(id);
    if (!node) return null;
    const el = boxOf(/** @type {Element} */ (node));
    const doc = /** @type {any} */ (el.ownerDocument ?? globalThis.document);
    // the window's inner size counts a classic scrollbar, which is inside the page; the client size stops short of it
    const win = doc?.defaultView;
    const w = win?.innerWidth > 0 ? win.innerWidth : doc?.documentElement?.clientWidth;
    const h = win?.innerHeight > 0 ? win.innerHeight : doc?.documentElement?.clientHeight;
    if (!(w > 0 && h > 0)) return null;
    const origin = el.getBoundingClientRect();
    return { left: -origin.left, top: -origin.top, right: w - origin.left, bottom: h - origin.top };
  };

  /** Whether `el` is the core's own element of the held dialog's host: no Program's node is one. @param {any} el */
  const isHeldHost = (el) => (ids.get(el) ?? VIEW_NODE_BASE) < VIEW_NODE_BASE && el.getAttribute?.("class") === HELD_MARK.HOST;

  /** The first node in `el` with the attribute `name`. @param {any} el @param {string} name @returns {any} */
  const marked = (el, name) => {
    for (const k of kidsOf(el)) {
      const found = /** @type {any} */ (k).hasAttribute?.(name) ? k : marked(k, name);
      if (found) return found;
    }
    return null;
  };

  /** Calls `f` once what was just patched has been painted: two display frames on. @param {() => void} f */
  const afterPaint = (f) => {
    const frame = globalThis.requestAnimationFrame ?? ((/** @type {() => void} */ g) => setTimeout(g, 16));
    frame(() => frame(f));
  };

  /**
   * Whether the held dialog's box holds more than it shows (a browser fact), told to the words the core drew for it,
   * until the box's end has been in view. A box not laid out yet shows neither.
   * @param {any} dialog
   */
  const measureHeld = (dialog) => {
    const box = marked(dialog, HELD_MARK.BOX);
    const words = marked(dialog, HELD_MARK.MORE);
    if (!box || !words || ended.has(box) || !(box.clientHeight > 0)) return;
    if (box.scrollHeight - box.clientHeight - box.scrollTop > SCROLL_SLACK) words.setAttribute(HELD_MARK.BELOW, "");
    else {
      ended.add(box);
      words.removeAttribute(HELD_MARK.BELOW);
    }
  };

  /** Measures the box again as it is scrolled or changes size. @param {any} dialog */
  const watchHeld = (dialog) => {
    const box = marked(dialog, HELD_MARK.BOX);
    if (!box) return;
    if (!heard.has(box)) {
      heard.add(box);
      box.addEventListener("scroll", () => measureHeld(dialog));
      if (typeof ResizeObserver !== "undefined") new ResizeObserver(() => measureHeld(dialog)).observe(box);
    }
    measureHeld(dialog);
  };

  /** Opens a dialog of the page's: a key's dialog stays over everything. @param {any} el @param {() => void} show */
  const shown = (el, show) => (hooks.raised ? hooks.raised(el, show) : show());

  /**
   * The dialog that holds a write (`HELD_MARK`): shown modal, in the browser's top layer with the page inert beneath, the
   * focus on the dialog itself so that no button is the default, and told to the core once it has been painted. Escape
   * presses the button the core marked for it. Only the core takes the dialog away.
   * @param {any} el
   */
  const showHeld = (el) => {
    if (!el.isConnected || !isHeldHost(el.parentNode)) return;
    if (!heard.has(el)) {
      heard.add(el);
      el.addEventListener("keydown", (/** @type {any} */ ev) => {
        if (ev.key !== "Escape") return;
        ev.preventDefault?.();
        if (!ev.repeat) marked(el, HELD_MARK.ESCAPE)?.click?.();
      });
      el.addEventListener("cancel", (/** @type {any} */ ev) => ev.preventDefault?.());
      // a browser closes a dialog on a second Escape whatever its `cancel` said
      el.addEventListener("close", () => {
        if (el.isConnected && !el.open) shown(el, () => el.showModal?.());
      });
    }
    const opened = !el.open;
    if (opened) shown(el, () => { el.showModal?.(); el.focus?.(); });
    // beneath a key's dialog this dialog is inert, and takes no focus
    else el.focus?.();
    watchHeld(el);
    const id = ids.get(el);
    const serial = el.getAttribute(HELD_MARK.SHOWN);
    afterPaint(() => {
      if (id === undefined || ids.get(el) !== id) return;
      measureHeld(el);
      forward(el, id, EVENT.CHANGE_VALUE, {}, { value: `${serial} ${performance.now()}` });
    });
  };

  /** @param {number} id @param {number} kind */
  const listen = (id, kind) => {
    const el = /** @type {Element} */ (need(id));
    if (kind === EVENT.CLICK) el.addEventListener("click", (ev) => { if (!hooks.sealed?.(ev)) hooks.event(id, kind, 0); });
    else if (kind === EVENT.CHANGE) {
      el.addEventListener("change", () => hooks.event(id, kind, /** @type {HTMLSelectElement} */ (el).selectedIndex));
    } else if (POINTER_EVENTS.has(kind)) {
      // a drag's handle (moves) or a held button (a cancel to send up) holds its pointer from the press
      if (kind === EVENT.POINTER_MOVE || kind === EVENT.POINTER_CANCEL) draggable.add(el);
      // a context menu (a right-click, a ctrl-click) takes the release from the page and would strand the note: a hold has none
      if (kind === EVENT.POINTER_DOWN && el.hasAttribute?.(HOLD_MARK.ATTR)) {
        el.addEventListener("contextmenu", (/** @type {any} */ ev) => ev.preventDefault?.());
      }
      el.addEventListener(/** @type {string} */ (POINTER_EVENTS.get(kind)), (/** @type {any} */ ev) => {
        // a press that was meant for a key's dialog; its release is let through, as nothing may stay held
        if (kind === EVENT.POINTER_DOWN && hooks.sealed?.(ev)) return;
        // a move over a hold element is the slide of a pointer held there: a hover is nothing (`[gesture.hold]`)
        if (kind === EVENT.POINTER_MOVE && el.hasAttribute?.(HOLD_MARK.ATTR) && !captured.has(ev.pointerId)) return;
        // the nearest handle captures: a nearer element that only forwards (a sender inside the handle) must not stop it
        if (kind === EVENT.POINTER_DOWN && draggable.has(el) && !caught.has(ev)) {
          caught.add(ev);
          capture(el, id, ev);
        }
        if ((kind === EVENT.POINTER_UP || kind === EVENT.POINTER_CANCEL) && captured.get(ev.pointerId)?.el === el) unhold(ev.pointerId);
        forward(el, id, kind, ev, { point: true });
      });
    } else if (kind === EVENT.ACTIVATE) {
      el.addEventListener("click", (ev) => {
        if (hooks.sealed?.(ev)) return;
        // a press the core judges by when it was made
        const value = el.hasAttribute?.(HELD_MARK.TIMED) ? String(ev.timeStamp) : undefined;
        forward(el, id, kind, ev, { point: true, value });
      });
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

  /** The strongest key mark at or above `el` (`own` beats `slider`; a value that is neither names no mark), or null. @param {any} el @returns {string | null} */
  const keyMarkOf = (el) => {
    let found = null;
    for (let at = el; at; at = at.parentNode) {
      const m = at.getAttribute?.(KEY_MARK.ATTR);
      if (m === KEY_MARK.OWN) return m;
      if (m === KEY_MARK.SLIDER) found = m;
    }
    return found;
  };

  /** The tag of `el`, upper case. @param {any} el */
  const tagOf = (el) => String(el?.tagName ?? el?.localName ?? "").toUpperCase();

  /**
   * Whether a key pressed on `el` is its own, so no instance has it: typing in a field or an editable box, anything pressed
   * inside an `own` mark, the slider keys on a range control or a `slider` mark, and the Space and Enter that press a button.
   * @param {any} el @param {any} ev
   */
  const keyIsOwn = (el, ev) => {
    const mark = keyMarkOf(el);
    if (mark === KEY_MARK.OWN || el?.isContentEditable) return true;
    const tag = tagOf(el);
    const range = tag === "INPUT" && el.type === "range";
    if (SLIDER_KEYS.has(ev.code) && (range || mark === KEY_MARK.SLIDER)) return true;
    if (tag === "BUTTON" && PRESS_KEYS.has(ev.code)) return true;
    return TYPING_TAGS.has(tag) && !range;
  };

  /** Whether a table entry is this key: the layout's letter first, then the physical key where the layout's letter is not Latin. @param {import("./abi.js").KeyEntry} e @param {any} ev @param {number} mods */
  const keyMatches = (e, ev, mods) => {
    if (e.mods !== KEY_MODS.ANY && e.mods !== mods) return false;
    if (e.key) {
      const k = String(ev.key ?? "");
      if (k.toLowerCase() === e.key.toLowerCase()) return true;
      // a letter of another script means the layout hides the Latin one: the physical key stands in. Any other key (a Latin letter, a symbol) is not this entry's.
      if (!(/\p{L}/u.test(k) && !/^[a-z]$/i.test(k))) return false;
    }
    return e.code === ev.code;
  };

  /**
   * A key event for an instance: the focused node when that instance made it (the core's ids are below `VIEW_NODE_BASE`, the
   * run's from it), else 0; and for a key-down the table entry that matched, one more than its index (`pointer`, 0 for none).
   * @param {number} instance @param {number} kind @param {any} ev @param {number} [entry]
   */
  const sendKey = (instance, kind, ev, entry = -1) => {
    const focus = idOf(ev.target ?? null);
    const node = (focus >= VIEW_NODE_BASE) === (instance === INSTANCE.RUN) ? focus : ROOT_NODE;
    hooks.key?.(instance, encodeEvent({ node, target: node, kind, mods: modsOf(ev), pointer: entry + 1, value: String(ev.code ?? "") }));
  };

  /**
   * A focused ARIA separator (a splitter) moves by the arrow keys of its orientation, Shift for five, and Home and End, as a
   * native range does: the page reads where it is from `aria-valuenow` and its range, and sends where the key would put it as
   * an `INPUT` on the node. Where it goes is the core's to say, and it writes `aria-valuenow` back. True when the key was one.
   * @param {any} ev
   */
  const onSeparatorKey = (ev) => {
    const el = ev.target;
    if (el?.getAttribute?.("role") !== "separator" || el.getAttribute("tabindex") === null) return false;
    // Ctrl, Cmd and Alt with an arrow are the browser's and the key table's, not a step of the gutter
    if (ev.ctrlKey || ev.metaKey || ev.altKey) return false;
    const now = Number.parseFloat(el.getAttribute("aria-valuenow") ?? "");
    if (!Number.isFinite(now)) return false;
    const min = Number.parseFloat(el.getAttribute("aria-valuemin") ?? "0") || 0;
    const max = Number.parseFloat(el.getAttribute("aria-valuemax") ?? "100") || 100;
    const vertical = el.getAttribute("aria-orientation") === "vertical";
    const [less, more] = vertical ? ["ArrowLeft", "ArrowRight"] : ["ArrowUp", "ArrowDown"];
    const step = ev.shiftKey ? SEPARATOR_BIG_STEP : SEPARATOR_STEP;
    let next;
    if (ev.code === less) next = now - step;
    else if (ev.code === more) next = now + step;
    else if (ev.code === "Home") next = min;
    else if (ev.code === "End") next = max;
    else return false;
    const node = idOf(el);
    ev.preventDefault?.();
    forward(el, node, EVENT.INPUT, ev, { value: String(Math.min(max, Math.max(min, next))) });
    return true;
  };

  /**
   * Return in a box marked `ENTER_MARK.SUBMIT` (one the core made) sends the box's value as an `ACTIVATE` on its node and stops
   * the line break. Shift, Alt, Ctrl or Cmd with it, and a Return that belongs to an IME composition, are the browser's.
   * @param {any} ev
   */
  const onSubmitKey = (ev) => {
    const el = ev.target;
    if (el?.getAttribute?.(ENTER_MARK.ATTR) !== ENTER_MARK.SUBMIT || !ids.has(el)) return false;
    if (ev.code !== "Enter" && ev.code !== "NumpadEnter") return false;
    if (ev.shiftKey || ev.altKey || ev.ctrlKey || ev.metaKey || ev.isComposing || ev.keyCode === IME_KEY_CODE) return false;
    ev.preventDefault?.();
    forward(el, /** @type {number} */ (ids.get(el)), EVENT.ACTIVATE, ev, { value: valueOf(el) });
    return true;
  };

  /**
   * Routes a key to the instance whose table has it (the editor core's first), and stops the browser's own action for it. A
   * key a typing control, an `own` mark or a slider keeps is left alone. A key-up always goes to the run worker, so it can
   * release what its key-down held, wherever the focus went.
   * @param {any} ev
   */
  const onKeyDown = (ev) => {
    // what a key's dialog holds is left alone: this listener hears a key before the dialog does
    if (!ev || typeof ev.code !== "string" || hooks.sealed?.(ev)) return;
    if (onSeparatorKey(ev) || onSubmitKey(ev) || keyIsOwn(ev.target, ev)) return;
    const mods = modsOf(ev);
    for (const instance of [INSTANCE.CORE, INSTANCE.RUN]) {
      const entry = tables[instance].findIndex((e) => keyMatches(e, ev, mods));
      if (entry < 0) continue;
      ev.preventDefault?.();
      sendKey(instance, EVENT.KEY_DOWN, ev, entry);
      return;
    }
  };

  const doc = /** @type {any} */ (root.ownerDocument ?? globalThis.document);
  doc?.addEventListener?.("keydown", onKeyDown, true);
  doc?.addEventListener?.("keyup", (/** @type {any} */ ev) => {
    if (ev && typeof ev.code === "string" && !hooks.sealed?.(ev)) sendKey(INSTANCE.RUN, EVENT.KEY_UP, ev);
  }, true);
  (doc?.defaultView ?? /** @type {any} */ (globalThis).window)?.addEventListener?.("blur", () => {
    hooks.key?.(INSTANCE.RUN, encodeEvent({ node: ROOT_NODE, target: ROOT_NODE, kind: EVENT.BLUR }));
  });

  /**
   * Keeps an instance's key table: the bytes of its last `KEYS` request. A table the page cannot read is no table.
   * @param {number} instance an `INSTANCE`
   * @param {Uint8Array} bytes
   */
  function setKeys(instance, bytes) {
    try {
      tables[instance] = readKeyTable(bytes);
    } catch (err) {
      console.error("an instance sent a key table the page cannot read", err);
      tables[instance] = [];
    }
  }

  /** @param {import("./abi.js").Frame} f */
  function apply(f) {
    const p = f.patches;
    const s = f.str;
    // a box marked to keep its end in view is pinned again after the patches if it was at its end before them
    const pinned = new Set();
    /** The nodes whose `REVEAL_MARK` was set in this frame, scrolled to after it. */
    const reveals = new Set();
    /** The dialogs told in this frame to show a write. */
    const holding = new Set();
    for (const el of scrollers) if (el.scrollTop + el.clientHeight >= el.scrollHeight - SCROLL_SLACK) pinned.add(el);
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
          moveTo(a[1], need(a[0]), a[2]);
          break;
        case OP.ATTR: {
          const el = /** @type {Element} */ (need(a[0]));
          const name = s(a[1], a[2]), value = s(a[3], a[4]);
          const was = name === CLEAR_MARK.ATTR ? el.getAttribute(name) : null;
          el.setAttribute(name, value);
          if (name === "wb-fit" && !fits.has(el)) {
            fits.add(el);
            if (typeof ResizeObserver !== "undefined") {
              fitObserver ??= new ResizeObserver((entries) => {
                for (const e of entries) if (fits.has(e.target)) fitLayers(e.target);
              });
              fitObserver.observe(el);
            }
          }
          // a changed clear mark empties the box, though a person is in it: the core says its words were taken
          if (name === CLEAR_MARK.ATTR && was !== null && was !== value) {
            /** @type {any} */ (el).value = "";
            held.delete(el);
          }
          if (LIVE_PROPS.has(name)) setProp(el, name, name === "value" ? value : "true");
          // a node asked into view (the Book pane's heading a link named) is scrolled to once the frame's patches are in
          if (name === REVEAL_MARK.ATTR) reveals.add(el);
          if (name === HELD_MARK.SHOWN) holding.add(el);
          if (name === SCROLL_MARK.ATTR) {
            if (value === SCROLL_MARK.END) {
              scrollers.add(el);
              pinned.add(el);
            } else scrollers.delete(el);
          }
          break;
        }
        case OP.REMOVE_ATTR: {
          const el = /** @type {Element} */ (need(a[0]));
          const name = s(a[1], a[2]);
          el.removeAttribute(name);
          if (name === SCROLL_MARK.ATTR) scrollers.delete(el);
          if (name === "wb-fit" && fits.delete(el)) fitObserver?.unobserve(el);
          break;
        }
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
        case OP.UNMARK_BOX: {
          const el = /** @type {Element} */ (need(a[0]));
          if (boxes.delete(el)) observer?.unobserve(el);
          break;
        }
        case OP.PIXELS: {
          // an image node's canvas (`[image.node]`): sized to the image, drawn from the frame's own bytes, which are read in place
          // (putImageData copies them before it returns) and kept nowhere
          const el = /** @type {HTMLCanvasElement} */ (need(a[0]));
          const ctx = typeof el.getContext === "function" ? el.getContext("2d") : null;
          if (!ctx) break;
          // the core makes these right (`image::judge`); a frame that does not is refused before it reads past the blob
          if (!a[1] || !a[2] || a[1] * a[2] * 4 !== a[4] || a[3] + a[4] > f.blob.length)
            throw new Error("malformed frame: pixels the blob does not hold");
          if (el.width !== a[1]) el.width = a[1];
          if (el.height !== a[2]) el.height = a[2];
          const base = f.blob.byteOffset + a[3];
          const data = new Uint8ClampedArray(/** @type {ArrayBuffer} */ (f.blob.buffer), base, a[4]);
          ctx.putImageData(new ImageData(data, a[1], a[2]), 0, 0);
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
    for (const el of pinned) if (scrollers.has(el)) el.scrollTop = el.scrollHeight;
    for (const el of fits) if (el.isConnected) fitLayers(el);
    for (const el of reveals) if (el.isConnected !== false) /** @type {any} */ (el).scrollIntoView({ block: "start" });
    reveals.clear();
    // once the frame has filled them
    for (const el of holding) showHeld(el);
  }

  /** Forgets every node but the root, for a restarted core. */
  function reset() {
    for (const el of boxes) observer?.unobserve(el);
    boxes.clear();
    fitObserver?.disconnect();
    fits.clear();
    draggable.clear();
    captured.clear();
    live.clear();
    scrollers.clear();
    held.clear();
    tables[INSTANCE.CORE] = [];
    root.textContent = "";
    nodes.clear();
    ids.clear();
    nodes.set(ROOT_NODE, root);
    ids.set(root, ROOT_NODE);
  }

  /** The hosts marked updating, to clear. @type {Set<Element>} */
  const updatingHosts = new Set();
  /** Whether the mark is on (`updating`). */
  let updatingOn = false;

  /**
   * Marks (`on`) or clears the hosts of the run worker's drawings while it owes the page an answer: each node the editor
   * core made (below `VIEW_NODE_BASE`, never the page's root) that holds a node the run worker made is set
   * `data-wb-updating`, which host.css dims and labels; the drawing is left as it is. The host holding `keep` (the node of
   * the gesture in flight) is left unmarked: it is not stale, and the person is using it.
   * @param {boolean} on
   * @param {number=} keep
   */
  function updating(on, keep) {
    updatingOn = on;
    for (const h of updatingHosts) h.removeAttribute("data-wb-updating");
    updatingHosts.clear();
    if (!on) return;
    const held = keep === undefined ? null : nodes.get(keep) ?? null;
    for (const [id, el] of nodes) {
      if (id < VIEW_NODE_BASE) continue;
      const host = el.parentNode;
      const hostId = host ? ids.get(host) : undefined;
      if (hostId === undefined || hostId >= VIEW_NODE_BASE || hostId === ROOT_NODE) continue;
      const h = /** @type {Element} */ (host);
      // the dialog is drawn whole and waits for the person, not for the run
      if (isHeldHost(h) || (held && h.contains(held))) continue;
      h.setAttribute("data-wb-updating", "");
      updatingHosts.add(h);
    }
  }

  /**
   * The gesture in flight moved to the node `keep` while the mark may be on: its host is the one in use now, so the marks
   * are drawn again around it. Nothing while the mark is off.
   * @param {number} keep
   */
  function holdUpdating(keep) {
    if (updatingOn) updating(true, keep);
  }

  return { apply, reset, setKeys, updating, holdUpdating, nodeOf: (/** @type {number} */ id) => nodes.get(id) ?? null, idOf: (/** @type {Node} */ el) => ids.get(el), clearKeys: (/** @type {number} */ instance) => { tables[instance] = []; }, count: () => nodes.size, viewportOf };
}

/**
 * The requests a frame carries, as plain records, for the caller to carry out.
 * @param {import("./abi.js").Frame} f
 * @returns {Array<{ kind: number, a: number, b: number, c: number, d: number, e: number, f: number }>}
 */
export function requestsOf(f) {
  const r = f.requests;
  const out = [];
  for (let i = 0; i + STRIDE.REQUEST <= r.length; i += STRIDE.REQUEST) out.push({ kind: r[i], a: r[i + 1], b: r[i + 2], c: r[i + 3], d: r[i + 4], e: r[i + 5], f: r[i + 6] });
  return out;
}
