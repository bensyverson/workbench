// The renderer the checker, the views and the file action share. It is not state: a run
// checks and hashes its state at every instant, and samples would grow without end.
import { patchOfRecord } from "./patch.js";
import { renderPatch } from "./synth.js";

export function render(record, notes, { frames }) {
  return renderPatch(patchOfRecord(record), notes, frames);
}
