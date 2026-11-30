// Draws boxes, rules and bitmap-font text into a palette image, with no imports. Spike code.

import { split, classOf } from "./estimate.js";

/** @import { Image } from "./png.js" */

/** A bitmap font: per code point, one number per row, the leftmost pixel the highest of `width` bits.
 * @typedef {{ width: number, height: number, glyphs: Map<number, number[]> }} Font */

/** Reads the parts of a BDF file the drawing needs. @param {string} text @returns {Font} */
export function parseBdf(text) {
  const [, w, h, ox, oy] = /** @type {RegExpExecArray} */ (/^FONTBOUNDINGBOX (-?\d+) (-?\d+) (-?\d+) (-?\d+)/m.exec(text)).map(Number);
  const glyphs = new Map();
  for (const block of text.split("STARTCHAR").slice(1)) {
    const cp = Number(/^ENCODING (-?\d+)/m.exec(block)?.[1]);
    const [, bw, bh, bx, by] = /** @type {RegExpExecArray} */ (/^BBX (-?\d+) (-?\d+) (-?\d+) (-?\d+)/m.exec(block)).map(Number);
    const hex = block.split("BITMAP")[1].split("ENDCHAR")[0].trim().split(/\s+/);
    const rows = new Array(h).fill(0);
    const top = h + oy - (by + bh);
    for (let i = 0; i < bh; i++) {
      const bits = parseInt(hex[i], 16) >>> (hex[i].length * 4 - bw);
      rows[top + i] = (bits << (w - bw - (bx - ox))) >>> 0;
    }
    glyphs.set(cp, rows);
  }
  return { width: w, height: h, glyphs };
}

export const PALETTE = /** @type {const} */ ({
  paper: [255, 255, 255], ink: [26, 26, 26], dim: [115, 115, 115], hair: [214, 214, 214],
  fill: [246, 246, 246], red: [226, 0, 26], blue: [0, 92, 197],
});

/** @typedef {keyof typeof PALETTE} Color */

/** @typedef {{ x: number, y: number, w: number, h: number }} Rect */

/**
 * @param {number} width  layout px
 * @param {number} height
 * @param {number} scale  image pixels per layout px
 * @param {Font} font
 * @param {Record<string, readonly [number, number, number]>} [palette]  colors by name; must have `paper`
 */
export function canvas(width, height, scale, font, palette = PALETTE) {
  const W = width * scale, H = height * scale;
  const index = Object.fromEntries(Object.keys(palette).map((k, i) => [k, i]));
  const pixels = new Uint8Array(W * H).fill(index.paper);
  const whole = { left: 0, top: 0, right: W, bottom: H };
  let bounds = whole;
  /** @param {number} x @param {number} y @param {number} w @param {number} h @param {string} color  image pixels */
  const raw = (x, y, w, h, color) => {
    for (let j = Math.max(bounds.top, y); j < Math.min(bounds.bottom, y + h); j++) {
      for (let i = Math.max(bounds.left, x); i < Math.min(bounds.right, x + w); i++) pixels[j * W + i] = index[color];
    }
  };
  const px = (/** @type {number} */ n) => Math.round(n * scale);
  const fill = (/** @type {Rect} */ r, /** @type {string} */ color) => raw(px(r.x), px(r.y), px(r.x + r.w) - px(r.x), px(r.y + r.h) - px(r.y), color);
  return {
    fill,
    /** Keeps later drawing inside a rect; without one, anywhere. @param {Rect} [r] */
    clip(r) {
      bounds = r ? { left: Math.max(0, px(r.x)), top: Math.max(0, px(r.y)), right: Math.min(W, px(r.x + r.w)), bottom: Math.min(H, px(r.y + r.h)) } : whole;
    },
    /** A one-layout-px outline inside the rect; `dash` draws it broken. @param {Rect} r @param {string} color @param {boolean} [dash] */
    stroke(r, color, dash = false) {
      const sides = [{ x: r.x, y: r.y, w: r.w, h: 1 }, { x: r.x, y: r.y + r.h - 1, w: r.w, h: 1 }, { x: r.x, y: r.y, w: 1, h: r.h }, { x: r.x + r.w - 1, y: r.y, w: 1, h: r.h }];
      for (const s of sides) {
        if (!dash) { fill(s, color); continue; }
        for (let at = 0; at < Math.max(s.w, s.h); at += 6) fill(s.w > 1 ? { ...s, x: s.x + at, w: Math.min(3, s.w - at) } : { ...s, y: s.y + at, h: Math.min(3, s.h - at) }, color);
      }
    },
    /**
     * Text whose left edge and top are layout px. Each glyph starts where `advance` (layout px) puts it, so the
     * text covers what the layout says it covers; a glyph the font lacks is a hollow box, two cells for a wide one.
     * @param {number} x @param {number} y @param {string} text @param {string} color
     * @param {(grapheme: string) => number} [advance]
     */
    text(x, y, text, color, advance) {
      let at = x;
      for (const g of split(text)) {
        const wide = classOf(g) === "wide" || classOf(g) === "emoji";
        const rows = font.glyphs.get(/** @type {number} */ (g.normalize("NFC").codePointAt(0)));
        const left = px(at), top = px(y);
        if (rows) {
          rows.forEach((bits, j) => {
            for (let i = 0; i < font.width; i++) if (bits & (1 << (font.width - 1 - i))) raw(left + i * scale, top + j * scale, scale, scale, color);
          });
        } else if (classOf(g) !== "zero") {
          const w = (wide ? 2 * font.width : font.width) - 1, h = font.height - 4;
          raw(left, top + 2 * scale, w * scale, scale, color); raw(left, top + (h + 1) * scale, w * scale, scale, color);
          raw(left, top + 2 * scale, scale, h * scale, color); raw(left + (w - 1) * scale, top + 2 * scale, scale, h * scale, color);
        }
        at += advance ? advance(g) : classOf(g) === "zero" ? 0 : (wide ? 2 : 1) * font.width;
      }
    },
    /** @returns {Image} */
    image: () => ({ width: W, height: H, pixels, palette: Object.values(palette).map((c) => /** @type {[number, number, number]} */ ([...c])) }),
  };
}
