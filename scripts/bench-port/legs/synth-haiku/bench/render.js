// The renderer (original/render.js): the phrase or what a person holds, through a patch, from time 0.
import { lengthOf, renderPatch, schedule } from "./synth.js";

export function renderAll(patch, notes) {
  const sounding = schedule(patch, notes);
  const rate = patch.settings.sampleRate;
  const seconds = lengthOf(patch, sounding);
  const frames = Math.max(1, Math.ceil(seconds * rate));
  const r = renderPatch(patch, sounding, frames);
  return { samples: r.samples, peak: r.peak, clipped: r.clipped, rate: rate, seconds: seconds, notes: sounding };
}
