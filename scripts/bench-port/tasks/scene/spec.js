// The scene task's oracle and inputs. Each entry's `oracle` calls the original JavaScript (examples/gallery/designed-camera)
// and shapes its answer as the declared signature has it; `cases` makes the arguments, seeded, from the example scene and
// made-up ones. Nothing here is given to a leg.
import { readFileSync } from "node:fs";
import { random } from "../../checker/random.js";

/** @import { Random } from "../../checker/random.js" */

const SCENE = new URL("../../../../examples/gallery/designed-camera/scene/", import.meta.url);
// Loaded by URL, so the type check does not take the untyped original in.
const { camera, project, photograph, depthAt, WIDE, HIGH } = await /** @type {Promise<any>} */ (import(new URL("optics.js", SCENE).href));
const KINDS = ["ball", "card", "cone", "lamp"];

/** The example scene, read by running its file against a builder that only records it. */
function example() {
  const text = readFileSync(new URL("examples/studio.js", SCENE), "utf8").replace(/^import .*$/gm, "").replace("export default", "return");
  const out = { eye: 0, backdrop: 0, shapes: /** @type {any[]} */ ([]) };
  const chain = { room: (/** @type {any} */ r) => { Object.assign(out, r); return chain; }, shape: (/** @type {string} */ _id, /** @type {any} */ s) => { out.shapes.push(s); return chain; } };
  new Function("scene", text)(() => chain)();
  return out;
}
const STUDIO = example();

/** @param {Random} r */
const hex = (r) => "#" + Array.from({ length: 6 }, () => "0123456789abcdef"[r.int(0, 15)]).join("");

/** @param {Random} r */
const lens = (r) => ({ focal: r.between(12, 200), aperture: r.between(0.5, 16), focus: r.between(0.4, 12), sensor: r.between(5, 60) });

/** @param {Random} r */
const shape = (r) => ({ kind: r.pick(KINDS), x: r.between(-1.5, 1.5), y: r.between(0, 1.5), z: r.between(0.4, 7.8), size: r.between(0.05, 1), color: hex(r) });

/** A scene: the example's, or a made-up one. @param {Random} r @param {number} i */
function scene(r, i) {
  if (i === 0 || r.chance(0.3)) return { shapes: STUDIO.shapes.map((s) => ({ ...s })), lens: i === 0 ? { focal: 70, aperture: 1.4, focus: 1.5, sensor: 36 } : lens(r), eye: STUDIO.eye, backdrop: STUDIO.backdrop };
  return { shapes: Array.from({ length: r.int(0, 8) }, () => shape(r)), lens: lens(r), eye: r.between(0.1, 2), backdrop: r.between(8, 30) };
}

/** @type {Map<string, string[]>} */
const pictures = new Map();
/** @param {any[]} a @returns {string[]} */
function picture(...a) {
  const key = JSON.stringify(a);
  const had = pictures.get(key);
  if (had) return had;
  /** @type {string[]} */
  const rows = photograph(...a);
  pictures.set(key, rows);
  return rows;
}

/** The scenes pixelLevels samples, so the original's picture of each is worked out once. */
const PIXEL_SCENES = 8;

/** @type {import("../../checker/spec.js").TaskSpec} */
export const spec = {
  camera: { n: 100, cases: (r) => [lens(r), r.between(0.1, 2)], oracle: (l, eye) => { const c = camera(l, eye); return { eye: c.eye, scale: c.scale }; } },
  blurAt: { n: 100, cases: (r) => [lens(r), r.between(0.3, 40)], oracle: (l, d) => camera(l, 1).blur(d) },
  limits: { n: 100, cases: (r) => [lens(r)], oracle: (l) => camera(l, 1).limits() },
  project: { n: 100, cases: (r) => [{ eye: r.between(0.1, 2), scale: r.between(20, 400) }, shape(r)], oracle: project },
  depthAt: { n: 200, cases: (r, i) => { const s = scene(r, i); return [s.shapes, s.lens, s.eye, s.backdrop, r.between(0, WIDE), r.between(0, HIGH)]; }, oracle: depthAt },
  pixelLevels: {
    n: 160,
    interp: 24,
    cases: (r, i) => { const s = scene(random(1000 + (i % PIXEL_SCENES)), i % PIXEL_SCENES); return [s.shapes, s.lens, s.eye, s.backdrop, r.int(0, WIDE - 1), r.int(0, HIGH - 1)]; },
    oracle: (shapes, l, eye, backdrop, i, j) => { const row = String(picture(shapes, l, eye, backdrop)[j]); return [0, 1, 2].map((k) => parseInt(row.slice(i * 6 + 2 * k, i * 6 + 2 * k + 2), 16)); },
    timing: { original: null }, // the original draws no single pixel: the oracle looks one up in a remembered picture
  },
  photograph: { n: 3, interp: 1, cases: (r, i) => { const s = scene(r, i); return [s.shapes, s.lens, s.eye, s.backdrop]; }, oracle: (...a) => picture(...a), timing: { original: photograph } },
};
