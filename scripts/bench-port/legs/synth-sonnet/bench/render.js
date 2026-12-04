import { lengthOf, renderPatch, schedule } from "./synth.js";

export function renderAll(patch, notes) {
  const sounding = schedule(patch, notes);
  const rate = patch.settings.sampleRate;
  const seconds = lengthOf(patch, sounding);
  const frames = Math.max(1, Math.ceil(seconds * rate));
  const made = renderPatch(patch, sounding, frames);
  return { samples: made.samples, peak: made.peak, clipped: made.clipped, rate: rate, seconds: seconds, notes: sounding };
}
