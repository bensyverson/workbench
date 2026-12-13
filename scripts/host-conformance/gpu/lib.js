// The Chrome half of gpu-parity's test: what the test itself can plant and what it knows. The page, the shaders and the figure
// are gpu-parity's (scripts/gpu-parity/lib.js, cases.js, crates/bench-gpu); this folder only runs them on the Chrome engine.

/**
 * One float of a readback moved far enough out of the kit's figure (1e-3) that the comparison must fail: a planted fault, to
 * see the check go red without touching the product (as `WB_BOOT_PLANT` is for boot). The factor alone would leave a zero
 * float zero, so a nudge travels with it.
 * @param {Buffer} bytes a readback (little-endian f32)
 * @returns {Buffer}
 */
export function plantDifference(bytes) {
  const out = Buffer.from(bytes);
  out.writeFloatLE(out.readFloatLE(0) * 1.05 + 0.01, 0);
  return out;
}
