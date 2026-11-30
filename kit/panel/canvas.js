// Boxes, rules and bitmap text into a palette image at 2x. Places are the solver's layout px; a font pixel is one
// image pixel, and each character starts where the solver's advances put it.

import { FONT } from "./font.js";
import { LINE, classOf, exactWidth, graphemes } from "./measure.js";

/** @import { Rect } from "./panel.js" */

export const SCALE = 2;

/** The theme's color names in light, and two no panel can use: `mark` for problems, `edge` for where things end. */
export const PALETTE = /** @type {const} */ ({
  paper: [255, 255, 255], ink: [24, 24, 24], dim: [118, 118, 118], hair: [200, 200, 200], shade: [236, 236, 236],
  accent: [0, 92, 197], good: [24, 122, 48], warn: [168, 100, 0], bad: [150, 28, 28], mark: [228, 0, 196], edge: [0, 150, 136],
});

/** @typedef {keyof typeof PALETTE} Ink */

/**
 * @param {number} width  layout px
 * @param {number} height
 */
export function canvas(width, height) {
  const W = Math.ceil(width * SCALE);
  const H = Math.ceil(height * SCALE);
  const names = Object.keys(PALETTE);
  const pixels = new Uint8Array(W * H).fill(names.indexOf("paper"));
  const whole = { left: 0, top: 0, right: W, bottom: H };
  let bounds = whole;
  const px = (/** @type {number} */ n) => Math.round(n * SCALE);

  /** In image px. @param {number} x @param {number} y @param {number} w @param {number} h @param {Ink} color */
  const raw = (x, y, w, h, color) => {
    const index = names.indexOf(color);
    const left = Math.max(bounds.left, x);
    const right = Math.min(bounds.right, x + w);
    if (right <= left) return;
    for (let j = Math.max(bounds.top, y); j < Math.min(bounds.bottom, y + h); j++) pixels.fill(index, j * W + left, j * W + right);
  };

  /** @param {Rect} r @param {Ink} color */
  const fill = (r, color) => raw(px(r.x), px(r.y), px(r.x + r.w) - px(r.x), px(r.y + r.h) - px(r.y), color);

  return {
    fill,
    /** Keeps later drawing inside a rect; without one, anywhere. @param {Rect} [r] */
    clip(r) {
      bounds = r ? { left: Math.max(0, px(r.x)), top: Math.max(0, px(r.y)), right: Math.min(W, px(r.x + r.w)), bottom: Math.min(H, px(r.y + r.h)) } : whole;
    },
    /** A 1 px outline inside the rect; `dash` draws it broken. @param {Rect} r @param {Ink} color @param {boolean} [dash] */
    stroke(r, color, dash = false) {
      const sides = [{ x: r.x, y: r.y, w: r.w, h: 1 }, { x: r.x, y: r.y + r.h - 1, w: r.w, h: 1 }, { x: r.x, y: r.y, w: 1, h: r.h }, { x: r.x + r.w - 1, y: r.y, w: 1, h: r.h }];
      for (const s of sides) {
        if (!dash) { fill(s, color); continue; }
        for (let at = 0; at < Math.max(s.w, s.h); at += 6) fill(s.w > 1 ? { ...s, x: s.x + at, w: Math.min(3, s.w - at) } : { ...s, y: s.y + at, h: Math.min(3, s.h - at) }, color);
      }
    },
    /**
     * One line of text with its top left at a place. A character the font lacks is a hollow box.
     * @param {number} x @param {number} y @param {string} text @param {Ink} color @param {boolean} [bold]
     */
    text(x, y, text, color, bold = false) {
      const top = px(y) + Math.floor((LINE * SCALE - FONT.height) / 2);
      let at = x;
      for (const g of graphemes(text)) {
        const advance = exactWidth(g);
        const rows = FONT.glyphs.get(/** @type {number} */ (g.normalize("NFC").codePointAt(0)));
        const left = px(at);
        if (rows) {
          for (const shift of bold ? [0, 1] : [0]) {
            rows.forEach((bits, j) => {
              for (let i = 0; i < FONT.width; i++) if (bits & (1 << (FONT.width - 1 - i))) raw(left + shift + i, top + j, 1, 1, color);
            });
          }
        } else if (classOf(g) !== "zero") {
          const w = Math.max(2, px(advance) - 2);
          const h = FONT.height - 4;
          raw(left, top + 2, w, 1, color);
          raw(left, top + h + 1, w, 1, color);
          raw(left, top + 2, 1, h, color);
          raw(left + w - 1, top + 2, 1, h, color);
        }
        at += advance;
      }
    },
    /** The width in layout px of text drawn by `text`, rounded up. @param {string} text */
    measure: (text) => Math.ceil(exactWidth(text)),
    image: () => ({ width: W, height: H, pixels, palette: Object.values(PALETTE) }),
  };
}

/** @typedef {ReturnType<typeof canvas>} Canvas */
