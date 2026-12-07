// The `ihash` golden: the fields Dialect's own `ihash` reference (kit/dialects/fields, the book's integer hash) over
// recorded inputs, for crates/bench-gpu's test of the `shade` package (kit/bench/packages/shade), whose `ihash` is
// that hash in `u32` Bench code. Inputs are whole numbers in the int32 range, as the reference reads its f32 arguments
// (`x | 0`); `out` is the reference's f64 answer, which the Rust side rounds to f32.
import { INTRINSICS } from "../../kit/dialects/fields/index.js";
import { random } from "../bench-port/checker/random.js";

const EDGE = [0, 1, -1, 2, -2, 255, -256, 65535, 65536, 0x12345678, -0x01234567, 2147483647, -2147483648];
const RANDOM_ROWS = 1200;
const SEED = 20261207;

/** @returns {Array<{ x: number, y: number, s: number, out: number }>} */
export function ihashGolden() {
  const ref = /** @type {(x: number, y: number, s: number) => number} */ (INTRINSICS.ihash.ref);
  /** @type {Array<[number, number, number]>} */
  const inputs = [];
  for (const x of EDGE) for (const y of [0, -1, 77, 2147483647]) for (const s of [0, 3, -5]) inputs.push([x, y, s]);
  const { next } = random(SEED);
  const word = () => (next() * 4294967296) | 0;
  // Small coordinates (the lattice noise reads) and whole words alike.
  for (let i = 0; i < RANDOM_ROWS; i++) inputs.push(i % 2 ? [word(), word(), word()] : [(word() % 4096), (word() % 4096), (word() % 16)]);
  return inputs.map(([x, y, s]) => ({ x, y, s, out: ref(x, y, s) }));
}
