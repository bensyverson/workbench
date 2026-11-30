// The kit's element for panel views, <wb-panel>: the host sets `layout` once and `snapshot` as the run plays, and
// listens for the same view events a render view's shell sends. It decides nothing: this only wires a real DOM to
// panel-live.js. A layout that fails is thrown from the `snapshot` setter, where the host lists it (H015) and shows the
// part's text. Only a page imports this file.

import { createPanelView } from "./panel-live.js";
import { SIZE, LINE } from "../panel/measure.js";
import { PANEL_TAG } from "./tag.js";

/** One monospace face at the solver's size, with nothing that would make a line wider than it measured. */
const STYLE = `
${PANEL_TAG} { display: block; position: relative; isolation: isolate; width: 100%; height: 100%; overflow: clip; background: var(--panel-paper); color: var(--panel-ink);
  font: 400 ${SIZE}px/${LINE}px ui-monospace, Menlo, Consolas, monospace; font-variant-ligatures: none; font-kerning: none; letter-spacing: normal; text-align: left; -webkit-text-size-adjust: none; text-size-adjust: none; }
${PANEL_TAG} * { box-sizing: border-box; margin: 0; padding: 0; scrollbar-width: none; }
${PANEL_TAG} *::-webkit-scrollbar { display: none; }
${PANEL_TAG} span { white-space: pre; }
${PANEL_TAG} button { border: 0; background: none; font: inherit; color: inherit; border-radius: 0; text-align: left; }
${PANEL_TAG} button:disabled { cursor: default; }
${PANEL_TAG} input[type="range"] { min-width: 0; }
`;

function definePanel() {
  class PanelShell extends HTMLElement {
    /** @type {ReturnType<typeof createPanelView> | null} */
    #view = null;
    /** @type {any} */
    #layout = null;
    /** @type {ResizeObserver | null} */
    #sizes = null;
    /** @type {(() => void) | null} */
    #onRelease = null;
    /** @param {Event} ev */
    #onScroll = (ev) => this.#view?.scrolled(ev.target);

    /** The view's pure layout function: the host sets it once, from the view's module. */
    set layout(fn) {
      this.#layout = fn;
      this.#view = createPanelView({
        host: this, doc: this.ownerDocument, layout: fn,
        send: (type, detail) => { this.dispatchEvent(new CustomEvent(type, { detail, bubbles: true })); },
        // two frames on: the snapshot that answers a commit is set at the end of the next frame. A throw here has no
        // caller to list it: the next snapshot's draw throws it to the host
        later: (f) => { requestAnimationFrame(() => requestAnimationFrame(() => { try { f(); } catch { /* said by the next snapshot */ } })); },
      });
    }
    get layout() { return this.#layout; }
    set snapshot(/** @type {unknown} */ snapshot) { this.#view?.snapshot(snapshot); }

    connectedCallback() {
      const root = this.ownerDocument;
      if (!root.getElementById("wb-panel-style")) root.head.appendChild(Object.assign(root.createElement("style"), { id: "wb-panel-style", textContent: STYLE }));
      this.#sizes = new ResizeObserver(() => this.#view?.resize());
      this.#sizes.observe(this);
      // a pointer let go ends what it was moving, wherever it is by then
      this.#onRelease = () => this.#view?.release();
      root.addEventListener("pointerup", this.#onRelease, true);
      root.addEventListener("pointercancel", this.#onRelease, true);
      // listeners on itself are added once: a view that failed and came back is the same element
      this.onpointerdown = (ev) => { if (ev.isPrimary) this.#view?.down(ev.target); };
      this.onclick = (ev) => this.#view?.click(ev.target, ev.timeStamp, ev.detail);
      this.oninput = (ev) => this.#view?.input(ev.target, "preview", ev.timeStamp);
      this.onchange = (ev) => this.#view?.input(ev.target, "commit", ev.timeStamp);
      this.onfocusout = (/** @type {FocusEvent} */ ev) => this.#view?.focusout(ev.target);
      // a scroll does not bubble, so each box's is heard on its way down; the same listener is added once
      this.addEventListener("scroll", this.#onScroll, true);
    }

    disconnectedCallback() {
      this.#sizes?.disconnect();
      this.#sizes = null;
      if (this.#onRelease) for (const type of ["pointerup", "pointercancel"]) this.ownerDocument.removeEventListener(type, this.#onRelease, true);
      this.#onRelease = null;
    }
  }
  customElements.define(PANEL_TAG, PanelShell);
}

if (typeof customElements !== "undefined" && !customElements.get(PANEL_TAG)) definePanel();
