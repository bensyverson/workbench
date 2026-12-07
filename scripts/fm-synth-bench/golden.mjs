// The JS FM synth's rendered phrases, as goldens for the Bench port's test (crates/wb-core/tests/it/fm_synth.rs):
//   node scripts/fm-synth-bench/golden.mjs > examples/fm-synth/golden.json
// For each preset: the frame count, the whole stream's FNV-1a hash over its integer samples (the output times 2^(bits-1)-1,
// rounded: the exact value a quantized sample is), peak, rms and clipped count of the JS renderer, the first 64 samples, and every `stride`th
// integer sample for a tolerance compare and for finding where a mismatch starts.
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { JS_DIR, loadPresets, renderable } from "./presets.mjs";

const { renderAll } = await import(pathToFileURL(join(JS_DIR, "render.js")).href);

const STRIDE = 97;

function fnv(ints) {
  let h = 0x811c9dc5;
  for (const v of ints) {
    for (const byte of [v & 255, (v >> 8) & 255, (v >> 16) & 255, (v >> 24) & 255]) {
      h ^= byte;
      h = Math.imul(h, 0x01000193) >>> 0;
    }
  }
  return h >>> 0;
}

const out = {};
for (const [name, p] of Object.entries(loadPresets())) {
  const patch = renderable(p);
  const { samples, peak, clipped, rate, seconds } = renderAll(patch, patch.phrase);
  const bits = patch.settings.bits;
  const scale = bits >= 24 ? 8388607 : 2 ** (bits - 1) - 1;
  const ints = Array.from(samples, (s) => Math.round(s * scale));
  out[name] = {
    rate, bits, scale, frames: samples.length, seconds, peak, clipped,
    fnv: fnv(ints),
    rms: Math.sqrt(samples.reduce((a, s) => a + s * s, 0) / samples.length),
    head: ints.slice(0, 64),
    stride: STRIDE,
    ints: ints.filter((_, i) => i % STRIDE === 0),
  };
}
console.log(JSON.stringify(out));
