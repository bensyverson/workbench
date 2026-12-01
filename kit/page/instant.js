// The millisecond grid the page stamps its inputs on, in exact rationals: a float floor of T * 1000 is off by one where
// the product falls just under a whole number (32.3 * 1000 is 32299.999999999996).
import { q, floorDiv, toNumber } from "../define/rational.js";

const MS = q(1, 1000);

/** The whole milliseconds in T, floored. @param {import("../define/rational.js").Q} T */
export const msFloor = (T) => floorDiv(T, MS);

/** The first millisecond strictly after T, in seconds. @param {import("../define/rational.js").Q} T */
export const msAfter = (T) => toNumber(q(msFloor(T) + 1, 1000));
