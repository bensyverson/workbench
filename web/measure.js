// Answers the core's request to measure strings: the browser's own text widths, one batch at a time. The core
// asks once in a frame (a `MEASURE` request, whose bytes `readMeasure` reads) and gets every width back in one
// call; it caches them by face and text, so a string is asked about once. It knows nothing of what the text is for.
import { encodeWidths, readMeasure } from "./abi.js";

/**
 * What a 2D canvas context offers that measuring needs.
 * @typedef {object} MeasureContext
 * @property {string} font
 * @property {(text: string) => { width: number }} measureText
 * @property {string} [fontKerning]
 * @property {string} [textRendering]
 * @property {string} [letterSpacing]
 */

/**
 * @param {() => MeasureContext} makeContext made on the first ask, so a page that never measures makes no canvas
 */
export function createMeasure(makeContext) {
  /** @type {MeasureContext | null} */
  let ctx = null;
  let face = "";
  return {
    /**
     * The widths (CSS pixels) of the strings a `MEASURE` request carries, as the bytes the core's `measured` call takes.
     * Ligatures, kerning and letter spacing are off, so a width is the sum of its characters' advances, as the page draws text.
     * @param {Uint8Array} bytes the request's bytes
     * @returns {Uint8Array}
     */
    answer(bytes) {
      const { job, asks } = readMeasure(bytes);
      const c = ctx ?? (ctx = makeContext());
      if (c.fontKerning !== "none") {
        c.fontKerning = "none";
        c.textRendering = "optimizeSpeed";
        c.letterSpacing = "0px";
      }
      const widths = asks.map((ask) => {
        if (ask.face !== face) {
          c.font = ask.face;
          face = ask.face;
        }
        return c.measureText(ask.text).width;
      });
      return encodeWidths(job, widths);
    },
  };
}

/**
 * The measuring a page does: a canvas of its document.
 * @param {{ createElement: (tag: string) => any }} doc
 */
export const measureInDocument = (doc) => createMeasure(() => doc.createElement("canvas").getContext("2d"));
