// The Grip math's goldens: `gripValue` and `roundNumber` from kit/page, over kit/page/test/grips.test.js's own cases and
// the corners of each kind (a rotation across the half turn, a scale from the center, a step counted from a minimum, a
// maximum that is no multiple of the step, float noise). crates/wb-ui/tests/it/grip_golden.rs reads them.
import { gripValue } from "../../kit/page/grips.js";
import { roundNumber } from "../../kit/page/round.js";

/** @typedef {Parameters<typeof gripValue>[0]} Drag */

/** @type {Array<[string, Drag]>} */
const DRAGS = [
  // kit/page/test/grips.test.js, "40b"
  ["translate adds the travel", { kind: "translate", v0: [1, 2], p0: [0, 0], p: [3, 4] }],
  ["length: the travel along the axis over the axis's length", { kind: "length", v0: 10, p0: [0, 0], p: [3, 4], axis: [2, 0] }],
  ["rotate a quarter turn in degrees", { kind: "rotate", v0: 0, p0: [1, 0], p: [0, 1], center: [0, 0], unit: "deg" }],
  ["rotate a quarter turn the other way in radians", { kind: "rotate", v0: 0, p0: [1, 0], p: [0, -1], center: [0, 0], unit: "rad" }],
  ["scale by the distance ratio", { kind: "scale", v0: 2, p0: [1, 0], p: [3, 0], center: [0, 0] }],
  ["length clamped to the max", { kind: "length", v0: 10, p0: [0, 0], p: [100, 0], axis: [1, 0], max: 40 }],
  ["length clamped to the min", { kind: "length", v0: 10, p0: [0, 0], p: [-100, 0], axis: [1, 0], min: 0 }],
  ["length rounded when whole", { kind: "length", v0: 1, p0: [0, 0], p: [1.6, 0], axis: [1, 0], whole: true }],
  ["length rounded to the step", { kind: "length", v0: 0, p0: [0, 0], p: [0.37, 0], axis: [1, 0], step: 0.25 }],
  ["Alt suspends the step", { kind: "length", v0: 0, p0: [0, 0], p: [0.37, 0], axis: [1, 0], step: 0.25, alt: true }],
  // "ZNpW0f": float noise
  ["no step: 0.1 + 0.2 is 0.3", { kind: "length", v0: 0.1, p0: [0, 0], p: [0.2, 0], axis: [1, 0] }],
  ["step 0.1 gives 0.3, not 0.30000000000000004", { kind: "length", v0: 0, p0: [0, 0], p: [0.29, 0], axis: [1, 0], step: 0.1 }],
  ["translate with float noise in both", { kind: "translate", v0: [0.1, 29], p0: [0, 0], p: [0.2, 0.4000000000000057] }],
  // a max that is no multiple of the step keeps its max
  ["a stepped Grip at its max stays at the max", { kind: "length", v0: 1.9, p0: [0, 0], p: [10, 0], axis: [1, 0], step: 0.7, min: 0, max: 2 }],
  // the corners
  ["length along a slanted axis", { kind: "length", v0: 3, p0: [10, 10], p: [16, 2], axis: [3, -4] }],
  ["length against the axis", { kind: "length", v0: 3, p0: [10, 10], p: [4, 10], axis: [2, 0] }],
  ["length: a step counted from the minimum", { kind: "length", v0: 1, p0: [0, 0], p: [0.52, 0], axis: [1, 0], step: 0.25, min: 0.1, max: 5 }],
  ["length: a fine step prints its own decimals", { kind: "length", v0: 0, p0: [0, 0], p: [0.00000031, 0], axis: [1, 0], step: 1e-7 }],
  ["length whole beats the step", { kind: "length", v0: 4, p0: [0, 0], p: [2.4, 0], axis: [1, 0], step: 0.5, whole: true }],
  ["length whole is held to its range first", { kind: "length", v0: 4, p0: [0, 0], p: [20.4, 0], axis: [1, 0], whole: true, min: 0, max: 10 }],
  ["rotate past the half turn takes the short way", { kind: "rotate", v0: 10, p0: [-1, 0.1], p: [-1, -0.1], center: [0, 0], unit: "deg" }],
  ["rotate about a center that is not the origin", { kind: "rotate", v0: 45, p0: [12, 5], p: [10, 7], center: [10, 5], unit: "deg" }],
  ["rotate in radians with a step", { kind: "rotate", v0: 0, p0: [1, 0], p: [1, 1], center: [0, 0], unit: "rad", step: 0.1 }],
  ["rotate in degrees with a step, held to its range", { kind: "rotate", v0: 80, p0: [1, 0], p: [0, 1], center: [0, 0], unit: "deg", step: 5, min: 0, max: 90 }],
  ["rotate with no travel", { kind: "rotate", v0: 33.3, p0: [2, 2], p: [2, 2], center: [0, 0] }],
  ["scale with the pointer back at the press", { kind: "scale", v0: 3, p0: [4, 0], p: [4, 0], center: [0, 0] }],
  ["scale from a press at the center is v0", { kind: "scale", v0: 3, p0: [1, 1], p: [9, 9], center: [1, 1] }],
  ["scale about a center that is not the origin", { kind: "scale", v0: 1.5, p0: [6, 4], p: [8, 7], center: [2, 1] }],
  ["scale to nothing", { kind: "scale", v0: 3, p0: [4, 0], p: [0, 0], center: [0, 0], min: 0.5 }],
  ["scale with a step", { kind: "scale", v0: 1, p0: [1, 0], p: [1.37, 0], center: [0, 0], step: 0.1 }],
  ["translate clamped per component", { kind: "translate", v0: [20, 30], p0: [20, 30], p: [180, -40], min: 0, max: 100 }],
  ["translate whole", { kind: "translate", v0: [1, 2], p0: [0, 0], p: [0.6, 0.4], whole: true }],
  ["translate stepped, Alt held", { kind: "translate", v0: [0, 0], p0: [0, 0], p: [0.37, 0.61], step: 0.25, alt: true }],
  ["translate stepped", { kind: "translate", v0: [0, 0], p0: [0, 0], p: [0.37, 0.61], step: 0.25 }],
];

/** @type {Array<[string, number, number | undefined, number | undefined, number | undefined]>} */
const ROUNDS = [
  ["float noise", 29.400000000000006, undefined, undefined, undefined],
  ["a whole number is never moved", 2 ** 53, undefined, undefined, undefined],
  ["sixteen typed digits are kept", 1234567890123456, undefined, undefined, undefined],
  ["a fraction of sixteen digits is kept", 0.1234567890123456, undefined, undefined, undefined],
  ["the largest double", Number.MAX_VALUE, undefined, undefined, undefined],
  ["the smallest double", 5e-324, undefined, undefined, undefined],
  ["negative zero is zero", -0, undefined, undefined, undefined],
  ["a negative step result of zero is zero", -0.0000001, 0.5, undefined, undefined],
  ["a step", 0.37, 0.25, undefined, undefined],
  ["a step from a minimum", 0.52, 0.25, 0.1, 5],
  ["a step past the max is clamped back", 4.9, 0.7, 0, 5],
  ["a step below the min is clamped back", -3, 0.7, 0, 5],
  ["a step of 1e-7", 0.00000031, 1e-7, undefined, undefined],
  ["a step of 0.1", 0.29, 0.1, undefined, undefined],
  ["a step of 3", 7.4, 3, undefined, undefined],
  ["a step with a fractional minimum", 2.26, 0.5, 0.1, undefined],
];

/** @returns {Record<string, unknown>} */
export function gripGoldens() {
  return {
    "crates/wb-ui/tests/golden/grips.json": {
      drags: DRAGS.map(([name, d]) => ({ name, drag: d, value: gripValue(d) })),
      rounds: ROUNDS.map(([name, n, step, min, max]) => ({ name, n, step: step ?? null, min: min ?? null, max: max ?? null, value: roundNumber(n, step, { min, max }) })),
    },
  };
}
