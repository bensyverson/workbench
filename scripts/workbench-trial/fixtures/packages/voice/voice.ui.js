import { defineUI } from "kit/define";
import { voice } from "./voice.grammar.js";

// Two views: the face (in the face frame, so a view of another part can be stacked on it) and the patch, a table of
// the voice's numbers. `depth` is a shared Control; `cutoff` is the voice's own, on its param.
export const voiceUI = defineUI(voice, {
  views: {
    face: { element: "voice-face", module: "./voice-face.js", label: "Face", frame: "face", reads: { signal: (s) => s.signal, pitch: (s) => s.pitch } },
    patch: { element: "voice-patch", module: "./voice-patch.js", label: "Patch", reads: { depth: (s) => s.depth, notes: (s) => s.notes } },
  },
  controls: {
    depth: { kind: "number", min: 0, max: 10, value: 0, label: "Depth" },
    cutoff: { kind: "number", min: 20, max: 2000, value: 440, to: "param.cutoff", label: "Cutoff" },
  },
});
