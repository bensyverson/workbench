// The renderer the views and the file action share. It is not state: a run checks and hashes
// its state at every instant, and samples would grow without end.
import { lengthOf, renderPatch, schedule } from "./synth.js";

// Render `notes` (the phrase or what a person holds) through `patch`, from time 0.
// Gives { samples, peak, clipped, rate, seconds, notes } with `notes` as they sound.
export function renderAll(patch, notes) {
  const sounding = schedule(patch, notes);
  const rate = patch.settings.sampleRate;
  const seconds = lengthOf(patch, sounding);
  const frames = Math.max(1, Math.ceil(seconds * rate));
  return { ...renderPatch(patch, sounding, frames), rate, seconds, notes: sounding };
}
