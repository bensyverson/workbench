// The cover over a page whose live views wait for the page's first gesture (the core's `LOCKED` request): a browser lets a
// page play sound and read MIDI only after one, and a Control that takes keys plays nothing before it either. The cover
// takes no pointer event itself: the gesture is whatever the person does next, which `boot.js` forwards.

/** What the cover says. */
export const LOCK_TEXT = "Click to start";

/** The attribute that marks the cover, for tests and for a stylesheet to find it. */
export const LOCK_ATTR = "data-wb-lock";

const STYLE = [
  "position:fixed", "inset:0", "z-index:1000", "display:flex", "align-items:center", "justify-content:center",
  "background:rgba(0,0,0,0.45)", "color:#fff", "font:600 1.5rem system-ui,sans-serif", "pointer-events:none",
].join(";");

/**
 * @param {Document} doc
 * @param {{ appendChild: (el: any) => any }} [parent] where the cover goes (the document's body by default)
 */
export function createLockOverlay(doc, parent = /** @type {any} */ (doc).body) {
  /** @type {any} */
  let cover = null;
  return {
    /** Shows the cover, or takes it away. @param {boolean} on */
    set(on) {
      if (on && !cover) {
        cover = doc.createElement("div");
        cover.setAttribute(LOCK_ATTR, "");
        cover.setAttribute("role", "status");
        cover.setAttribute("style", STYLE);
        cover.textContent = LOCK_TEXT;
        parent.appendChild(cover);
      } else if (!on && cover) {
        cover.remove();
        cover = null;
      }
    },
    /** Whether the cover is up. */
    get shown() {
      return cover !== null;
    },
  };
}
