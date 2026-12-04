// The grotesk task's oracle and inputs. Each entry's `oracle` calls the original JavaScript (examples/gallery/grotesk);
// `cases` makes the arguments, seeded, from the presets and made-up faces, contours and custom glyphs. For an entry
// with no declared signature, they are the arguments its note names. Nothing here is given to a leg.
import { readFileSync, readdirSync } from "node:fs";

/** @import { Random } from "../../checker/random.js" */

const SRC = new URL("../../../../examples/gallery/grotesk/grotesk/", import.meta.url);
/** Loaded by URL, so the type check does not take the untyped original in. @param {string} f @returns {Promise<any>} */
const load = (f) => import(new URL(f, SRC).href);
const prims = await load("prims.js");
const { faceOf, PARAM_NAMES, PARAM_LIMITS } = await load("face.js");
const { LOWER } = await load("lower.js");
const { UPPER } = await load("upper.js");
const { DIGITS, MARKS, notdef } = await load("digits.js");
const { customGlyph, HEIGHTS } = await load("custom.js");
const { buildFace, nameOf, GLYPH_NAMES } = await load("build.js");

const LOWERCASE = Object.keys(LOWER);
const MARK = Object.keys(MARKS);
/** The characters the task leaves out of the face. */
const LEFT_OUT = new Set([...Object.keys(UPPER), ...Object.keys(DIGITS)]);

/** A preset's params and custom glyphs, read by running its file against a builder that only records it. @param {string} file */
function preset(file) {
  const text = readFileSync(new URL(`examples/${file}`, SRC), "utf8").replace(/^import .*$/gm, "").replace("export default", "return");
  /** @type {Record<string, number>} */
  const values = {};
  /** @type {any[]} */
  const customs = [];
  /** @type {any} */
  const chain = new Proxy({}, { get: (_t, key) => (/** @type {any[]} */ ...a) => {
    if (key === "param") values[a[0]] = a[1].value;
    else if (key === "glyph") customs.push({ glyph: a[0], calls: [] });
    else if (key !== "kern") customs[customs.length - 1].calls.push({ slot: key, args: a });
    return chain;
  } });
  new Function("face", text)(() => chain)();
  return { values: Object.fromEntries(PARAM_NAMES.map((/** @type {string} */ n) => [n, values[n]])), customs };
}
const FILES = readdirSync(new URL("examples/", SRC)).filter((f) => f.endsWith(".js")).sort((a, b) => Number(b === "regular.js") - Number(a === "regular.js") || a.localeCompare(b));
const PRESETS = FILES.map(preset);

/** Param values: the regular first, then a preset or made-up numbers inside the declared limits. @param {Random} r @param {number} i */
function values(r, i) {
  if (i === 0) return { ...PRESETS[0].values };
  if (r.chance(0.3)) return { ...r.pick(PRESETS).values };
  const v = Object.fromEntries(PARAM_NAMES.map((/** @type {string} */ n) => [n, r.between(PARAM_LIMITS[n][0], PARAM_LIMITS[n][1])]));
  v.xHeight = Math.min(v.xHeight, v.capHeight - 1);
  v.aStorey = r.pick([1, 2]);
  v.gStorey = r.pick([1, 2]);
  if (r.chance(0.5)) v.slant = 0;
  if (r.chance(0.4)) v.serif = 0;
  return v;
}
/** @param {Random} r @param {number} i */
const face = (r, i) => faceOf(values(r, i));

/** A made-up contour in the original's form. @param {Random} r */
function contour(r) {
  const at = (/** @type {string} */ type) => ({ x: r.chance(0.1) ? r.pick([0, -0.04, 0.05, 12.25]) : r.between(-300, 900), y: r.chance(0.1) ? r.pick([0, -0.04, 0.15]) : r.between(-300, 900), type });
  const curved = r.chance(0.5);
  const out = [at(curved ? "CURVE" : "LINE")];
  for (let s = r.int(1, 6); s > 0; s--) {
    if (r.chance(0.5)) out.push(at("OFFCURVE"), at("OFFCURVE"), at("CURVE"));
    else out.push(at("LINE"));
  }
  if (curved) out.push(at("OFFCURVE"), at("OFFCURVE"));
  return out;
}

/** Contours: a glyph's own, or made-up ones. @param {Random} r @param {number} i @returns {any[]} */
function contours(r, i) {
  if (i === 1) return [];
  if (i === 0 || r.chance(0.5)) return LOWER[i === 0 ? "o" : r.pick(LOWERCASE)](face(r, i)).c;
  return Array.from({ length: r.int(1, 6) }, () => contour(r));
}

/** One builder call. @param {Random} r */
function call(r) {
  if (r.chance(0.4)) return { method: "l", args: [r.between(-300, 600), r.between(-300, 600)] };
  const a0 = r.chance(0.5) ? r.int(-4, 4) * (Math.PI / 2) : r.between(-6, 6);
  const turn = r.chance(0.5) ? r.pick([-4, -2, -1, 1, 2, 4]) * (Math.PI / 2) : r.between(-2 * Math.PI, 2 * Math.PI);
  return { method: "arc", args: [r.between(-100, 400), r.between(-100, 400), r.between(2, 300), r.between(2, 300), a0, a0 + turn, r.between(0.55, 0.9)] };
}

/** @param {Random} r @param {number} i @returns {[number, number, any[]]} */
function pathCase(r, i) {
  if (i === 0) return [300, 250, [{ method: "arc", args: [100, 250, 200, 250, 0, 2 * Math.PI, 0.6] }]]; // closes on itself
  const calls = Array.from({ length: r.int(0, 4) }, () => call(r));
  const first = calls[0];
  if (first?.method === "arc") {
    const [cx, cy, rx, ry, a0] = first.args;
    return [cx + rx * Math.cos(a0), cy + ry * Math.sin(a0), calls];
  }
  return [r.between(-100, 400), r.between(-100, 400), calls];
}

/** @param {number} x @param {number} y @param {Array<{ method: string, args: number[] }>} calls */
function drawn(x, y, calls) {
  const p = prims.path(x, y);
  for (const c of calls) p[c.method](...c.args);
  return p.done();
}

/** Points in either turn: a box, a triangle, a slanted stroke or a star. @param {Random} r */
function points(r) {
  const n = r.int(3, 8);
  const turn = r.chance(0.5) ? 1 : -1;
  return Array.from({ length: n }, (_, k) => { const a = (turn * 2 * Math.PI * k) / n, q = r.between(20, 300); return [100 + q * Math.cos(a), 100 + q * Math.sin(a)]; });
}

/** Code points a custom glyph may draw here: a covered character, or one only it draws (one above U+FFFF). */
const CODES = [97, 103, 111, 122, 32, 46, 33, 124, 95, 43, 233, 0x2192, 0x1f600];

/** @param {Random} r */
function drawingCall(r) {
  const slot = r.pick(["stem", "bar", "ring", "arch"]);
  const x0 = r.int(-100, 300), x1 = x0 + r.int(60, 600), from = r.pick(HEIGHTS), to = r.pick(HEIGHTS);
  const arg = slot === "stem" ? { x: x0, from, to } : slot === "bar" ? { x0, x1, at: from } : slot === "ring" ? { x0, x1, from, to } : { x0, x1 };
  return { slot, args: [arg] };
}

/** A custom glyph; now and then one with no metrics, which draws no character. @param {Random} r @param {string} name */
function custom(r, name) {
  const calls = Array.from({ length: r.int(0, 5) }, () => drawingCall(r));
  if (!r.chance(0.1)) calls.splice(r.int(0, calls.length), 0, /** @type {any} */ ({ slot: "metrics", args: [{ code: r.pick(CODES) }] }));
  return { glyph: name, calls };
}

/** @param {Random} r @param {number} i */
const customs = (r, i) => (i === 0 ? structuredClone(PRESETS[0].customs) : Array.from({ length: r.int(0, 4) }, (_, k) => custom(r, r.pick(["pipe", "bar", "x.alt", "two words"]) + k)));

const NAMED = [...Object.keys(GLYPH_NAMES), "", "a", "Z", "|", "é", "→", "\u{1f600}", "\"", "\\"];

/** @type {import("../../checker/spec.js").TaskSpec} */
export const spec = {
  path: { n: 120, cases: pathCase, oracle: drawn },
  poly: { n: 100, cases: (r) => [points(r)], oracle: prims.poly },
  ring: { n: 100, cases: (r, i) => [face(r, i), r.between(-50, 400), r.between(-50, 400), r.between(1, 350), r.between(1, 350)], oracle: prims.ring },
  band: { n: 100, cases: (r, i) => { const a0 = r.between(-3.2, 3.2); return [face(r, i), r.between(-50, 400), r.between(-50, 400), r.between(1, 350), r.between(1, 350), a0, a0 + r.between(-6.2, 6.2)]; }, oracle: prims.band },
  shift: { n: 100, cases: (r, i) => [contours(r, i), r.between(-200, 200), r.chance(0.3) ? null : r.between(-200, 200)], oracle: (c, dx, dy) => prims.shift(c, dx, dy ?? undefined) },
  shear: { n: 100, cases: (r, i) => [contours(r, i), r.between(-0.4, 0.4)], oracle: prims.shear },
  rot180: { n: 100, cases: (r, i) => [contours(r, i), r.between(-200, 400), r.between(-200, 400)], oracle: prims.rot180 },
  bounds: { n: 100, cases: (r, i) => [contours(r, i)], oracle: prims.bounds },
  pathData: { n: 120, cases: (r, i) => [contours(r, i)], oracle: prims.pathData },
  fromPathData: { n: 120, cases: (r, i) => [prims.pathData(contours(r, i))], oracle: prims.fromPathData },
  faceOf: { n: 100, cases: (r, i) => [values(r, i)], oracle: faceOf },
  LOWER: { n: 130, cases: (r, i) => [face(r, i), LOWERCASE[i % LOWERCASE.length]], oracle: (F, ch) => LOWER[ch](F) },
  MARKS: { n: 70, cases: (r, i) => [face(r, i), MARK[i % MARK.length]], oracle: (F, ch) => MARKS[ch](F) },
  notdef: { n: 60, cases: (r, i) => [face(r, i)], oracle: notdef },
  customGlyph: { n: 100, cases: (r, i) => [face(r, i), i === 0 ? structuredClone(PRESETS[0].customs[0]) : custom(r, `g${i}`)], oracle: customGlyph },
  nameOf: { n: NAMED.length, cases: (_r, i) => [NAMED[i % NAMED.length]], oracle: nameOf },
  // The original's face holds the capitals and digits too; dropping them leaves what it builds with those two empty,
  // in the same order, as long as no custom draws one of them.
  // and it is not timed against: it would also draw the capitals and digits the rewrite leaves out
  buildFace: { n: 20, interp: 4, cases: (r, i) => [face(r, i), customs(r, i)], oracle: (F, c) => buildFace(F, c).filter((/** @type {any} */ g) => !LEFT_OUT.has(g.ch)), timing: { original: null } },
};
