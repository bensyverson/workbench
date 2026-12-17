// Rung A's oracle (design section 3): the time law of tasks/motion.files/motion.md in f64 and millimeters. The drilled
// block (a 20 mm aluminum cube, an 8 mm hole along z) slides 30 mm toward +z over 2 s by smoothstep; the ball (20 mm
// across) goes once around the z axis on a circle of radius 25 mm in the xy plane, counterclockwise from +x, at an even pace.
// The probe asks eight yes-or-no questions at each of four times; the answers here are the exact solids' membership.

export const LENGTH = 2;
export const SLIDE = 30;
export const RADIUS = 25;
/** The times the adapter's probe answers at, seconds. */
export const TIMES = [0, 0.5, 1, 2];
const HALF = 10;
const HOLE = 4;
const BALL = 10;
/** The block's faces are tried this far inside and outside, so its position is bracketed within it (mm). */
const FACE = 0.05;

/** Smoothstep: 3 u^2 - 2 u^3. @param {number} u */
export const smoothstep = (u) => u * u * (3 - 2 * u);

/** The block's slide along z at time t, held at its ends. @param {number} t */
export const blockZ = (t) => SLIDE * smoothstep(Math.max(0, Math.min(1, t / LENGTH)));

/** The ball's center at time t: once around in LENGTH, counterclockwise from +x. @param {number} t @returns {number[]} */
export const ballCenter = (t) => [RADIUS * Math.cos((2 * Math.PI * t) / LENGTH), RADIUS * Math.sin((2 * Math.PI * t) / LENGTH), 0];

/** @param {number[]} p @param {number[]} c */
const dist = (p, c) => Math.hypot(p[0] - c[0], p[1] - c[1], p[2] - c[2]);

/** Whether the point is inside the ball at time t. @param {number} t @param {number[]} p */
export const insideBall = (t, p) => dist(p, ballCenter(t)) <= BALL;

/** Whether the point is inside the drilled block at time t (the hole is empty). @param {number} t @param {number[]} p */
export const insideBlock = (t, p) => Math.abs(p[0]) <= HALF && Math.abs(p[1]) <= HALF && Math.abs(p[2] - blockZ(t)) <= HALF && Math.hypot(p[0], p[1]) >= HOLE;

/** Rounded to 6 decimals, so the spec and the checker hold the same numbers (and -0 is 0). @param {number} x */
const r6 = (x) => Number(x.toFixed(6)) + 0;

/**
 * The eight points of one time. Ball: its center, a point 1 mm inside its skin and one 1 mm outside it, both out along the
 * circle's radius. Block: its wall (x = 7, y = 0, past the 4 mm hole) 0.05 mm inside and outside each z face, then the middle
 * of the hole's axis. @param {number} t @returns {{ ball: number[][], block: number[][] }}
 */
export function probePoints(t) {
  const c = ballCenter(t);
  const u = [Math.cos((2 * Math.PI * t) / LENGTH), Math.sin((2 * Math.PI * t) / LENGTH)];
  const along = (/** @type {number} */ d) => [r6(c[0] + d * u[0]), r6(c[1] + d * u[1]), 0];
  const z = blockZ(t);
  return {
    ball: [[r6(c[0]), r6(c[1]), 0], along(BALL - 1), along(BALL + 1)],
    block: [[7, 0, r6(z + HALF - FACE)], [7, 0, r6(z + HALF + FACE)], [7, 0, r6(z - HALF + FACE)], [7, 0, r6(z - HALF - FACE)], [0, 0, r6(z)]],
  };
}

/**
 * What the eight answers at time t should be, as a string of 1 (inside) and 0: the ball's three, then the block's five.
 * `at` is the time the scene is actually at when asked (t, unless it has looped: the points of t = 2 asked of the scene at 0).
 * @param {number} t @param {number} [at]
 */
export function expectedBits(t, at = t) {
  const pts = probePoints(t);
  return [...pts.ball.map((p) => insideBall(at, p)), ...pts.block.map((p) => insideBlock(at, p))].map((b) => (b ? "1" : "0")).join("");
}

/** What each of the eight answers is about, in order. */
export const BIT_NAMES = [
  "the ball's center",
  "the ball 1 mm inside its skin",
  "the ball 1 mm outside its skin",
  "the block's wall just inside its +z face",
  "the block's wall just outside its +z face",
  "the block's wall just inside its -z face",
  "the block's wall just outside its -z face",
  "the hole's axis at the block's middle",
];
