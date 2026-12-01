// A parsed .glyphs plist as glyphs: name, width, and each path's typed nodes. Only what the checker judges.

/**
 * @typedef {{ x: number, y: number, type: string }} Node
 * @typedef {{ closed: boolean, nodes: Node[] }} GlyphPath
 * @typedef {{ name: string, width: number | null, paths: GlyphPath[] }} Glyph
 */

/** @param {unknown} v @returns {v is Record<string, any>} */
const isDict = (v) => typeof v === "object" && v !== null && !Array.isArray(v);

/** @param {string} s @param {string} what @returns {Node} */
function nodeOf(s, what) {
  const m = /^\s*(-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)\s+([A-Z]+)/.exec(String(s));
  if (!m) throw new Error(`${what}: a node must read "<x> <y> <TYPE>", not ${JSON.stringify(s)}`);
  return { x: Number(m[1]), y: Number(m[2]), type: m[3] };
}

/**
 * The glyphs of a parsed document. Throws an Error naming what is missing.
 * @param {unknown} doc @returns {Glyph[]}
 */
export function glyphsOf(doc) {
  if (!isDict(doc) || !Array.isArray(doc.glyphs)) throw new Error("the document has no glyphs array");
  return doc.glyphs.map((/** @type {any} */ g, /** @type {number} */ k) => {
    if (!isDict(g) || typeof g.glyphname !== "string") throw new Error(`glyph ${k} has no glyphname`);
    const layer = Array.isArray(g.layers) && isDict(g.layers[0]) ? g.layers[0] : {};
    const paths = (Array.isArray(layer.paths) ? layer.paths : []).map((/** @type {any} */ p) => ({
      closed: isDict(p) && String(p.closed) === "1",
      nodes: (isDict(p) && Array.isArray(p.nodes) ? p.nodes : []).map((/** @type {string} */ n) => nodeOf(n, `glyph ${g.glyphname}`)),
    }));
    const width = layer.width === undefined ? null : Number(layer.width);
    return { name: g.glyphname, width: Number.isFinite(width) ? width : null, paths };
  });
}

/** Every glyph's coordinates, flat, in file order: what a mutation check compares. @param {Glyph[]} glyphs @returns {Array<[string, number[]]>} */
export const flatCoordinates = (glyphs) => glyphs.map((g) => [g.name, g.paths.flatMap((p) => p.nodes.flatMap((n) => [n.x, n.y]))]);

/**
 * The signed area of a glyph's paths with every node taken as a polygon vertex: not the true ink area, but it moves
 * with the outline, in one direction when the strokes thicken.
 * @param {Glyph} g
 */
export function inkArea(g) {
  let total = 0;
  for (const p of g.paths) {
    const n = p.nodes;
    for (let i = 0; i < n.length; i++) {
      const a = n[i], b = n[(i + 1) % n.length];
      total += (a.x * b.y - b.x * a.y) / 2;
    }
  }
  return total;
}
