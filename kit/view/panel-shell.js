// The kit's element for panel views, <wb-panel>: the host sets `layout` once and `snapshot` as the run plays, and
// listens for the same view events a render view's shell sends. It decides nothing: this only wires a real DOM to
// panel-live.js. A layout that fails is thrown from the `snapshot` setter, where the host lists it (H015) and shows the
// part's text. Only a page imports this file.

import { createPanelView } from "./panel-live.js";
import { releasedOutside } from "./release.js";
import { PANEL_STYLE } from "./panel-draw.js";
import { PANEL_TAG } from "./tag.js";

function definePanel() {
  class PanelShell extends HTMLElement {
    /** @type {ReturnType<typeof createPanelView> | null} */
    #view = null;
    /** @type {any} */
    #layout = null;
    /** @type {ResizeObserver | null} */
    #sizes = null;
    /** @type {((ev: Event) => void) | null} */
    #onRelease = null;
    /** @type {((ev: Event) => void) | null} */
    #onPress = null;

    /** The view's pure layout function: the host sets it once, from the view's module. */
    set layout(fn) {
      this.#layout = fn;
      this.#view = createPanelView({
        host: this, doc: this.ownerDocument, layout: fn,
        send: (type, detail) => { this.dispatchEvent(new CustomEvent(type, { detail, bubbles: true })); },
        // two frames on: the snapshot that answers a commit is set at the end of the next frame. A throw here has no
        // caller to list it: the next snapshot's draw throws it to the host
        later: (f) => { requestAnimationFrame(() => requestAnimationFrame(() => { try { f(); } catch { /* said by the next snapshot */ } })); },
        outside: (from, to) => releasedOutside(this, from, to),
      });
    }
    get layout() { return this.#layout; }
    set snapshot(/** @type {unknown} */ snapshot) { this.#view?.snapshot(snapshot); }

    connectedCallback() {
      const root = this.ownerDocument;
      if (!root.getElementById("wb-panel-style")) root.head.appendChild(Object.assign(root.createElement("style"), { id: "wb-panel-style", textContent: PANEL_STYLE }));
      this.#sizes = new ResizeObserver(() => this.#view?.resize());
      this.#sizes.observe(this);
      // a pointer let go ends what it was moving, wherever it is by then
      this.#onRelease = (ev) => this.#view?.release(ev.type === "pointerup" ? ev : undefined);
      root.addEventListener("pointerup", this.#onRelease, true);
      root.addEventListener("pointercancel", this.#onRelease, true);
      // capture phase: before this element takes the press for itself
      this.#onPress = (/** @type {any} */ ev) => { if (ev.isPrimary) this.#view?.forget(); };
      root.addEventListener("pointerdown", this.#onPress, true);
      // listeners on itself are added once: a view that failed and came back is the same element
      this.onpointerdown = (ev) => { if (ev.isPrimary) this.#view?.down(ev.target, ev); };
      this.onclick = (ev) => this.#view?.click(ev.target, ev.timeStamp, ev.detail);
      this.oninput = (ev) => this.#view?.input(ev.target, "preview", ev.timeStamp);
      this.onchange = (ev) => this.#view?.input(ev.target, "commit", ev.timeStamp);
      this.onfocusout = (/** @type {FocusEvent} */ ev) => this.#view?.focusout(ev.target);
    }

    disconnectedCallback() {
      this.#sizes?.disconnect();
      this.#sizes = null;
      if (this.#onRelease) for (const type of ["pointerup", "pointercancel"]) this.ownerDocument.removeEventListener(type, this.#onRelease, true);
      this.#onRelease = null;
      if (this.#onPress) this.ownerDocument.removeEventListener("pointerdown", this.#onPress, true);
      this.#onPress = null;
    }
  }
  customElements.define(PANEL_TAG, PanelShell);
}

if (typeof customElements !== "undefined" && !customElements.get(PANEL_TAG)) definePanel();
