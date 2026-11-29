// The stage canvas's backing and the mapping between the client and stage units (leaf 3y7dmG). Stage units are
// kit/page's canvas pixels: the shown frame's units from its box's corner, one to one with `page.size`. A vector
// picture is backed at the canvas's CSS size times devicePixelRatio and drawn through a scale from stage units, so
// it is sharp at any size and density; a renderer profile that asks for whole pixels (`pixels`, the Game Boy's) is
// backed one unit a pixel and stretched by CSS without smoothing, as pixel art wants. A pointer and a Grip map by the
// stage's size, never by the backing. No DOM.

/** @typedef {{ width: number, height: number }} Size */
/** @typedef {{ left: number, top: number, width: number, height: number }} Rect */

/**
 * The canvas's backing for a stage: its pixel size, the scale from stage units to it, and whether it is pixel art.
 * @param {{ size: Size, css: Size, dpr: number, profile?: { pixels?: boolean } | null }} o  `css` the canvas's laid-out size (0 while hidden)
 * @returns {{ width: number, height: number, scale: [number, number], pixels: boolean }}
 */
export function stageBacking({ size, css, dpr, profile = null }) {
  const pixels = profile?.pixels === true;
  if (pixels || !(css.width > 0 && css.height > 0)) return { width: size.width, height: size.height, scale: [1, 1], pixels };
  const k = Number.isFinite(dpr) && dpr > 0 ? dpr : 1;
  const width = Math.max(1, Math.round(css.width * k)), height = Math.max(1, Math.round(css.height * k));
  return { width, height, scale: [width / size.width, height / size.height], pixels };
}

/** A client point in stage units. @param {{ clientX: number, clientY: number }} e @param {Rect} rect the canvas's box @param {Size} size the stage's @returns {[number, number]} */
export const clientToStage = (e, rect, size) => [((e.clientX - rect.left) * size.width) / rect.width, ((e.clientY - rect.top) * size.height) / rect.height];

/** A stage point as an offset in CSS pixels inside the canvas's box. @param {number[]} p @param {Rect} rect @param {Size} size @returns {[number, number]} */
export const stageToClient = (p, rect, size) => [(p[0] * rect.width) / size.width, (p[1] * rect.height) / size.height];
