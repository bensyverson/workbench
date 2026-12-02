import { defineUI, split, tabs } from "kit/define";
import { fm } from "./fm.grammar.js";
import { KEYS_FIRST, KEYS_COUNT } from "./pitch.js";

// Two piano rows, one key code per note: Z..M are C3..B3, Q..I are C4..C5, with the black keys
// on the row above each. `first` is the MIDI note of key 0, so a MIDI keyboard plays the same notes.
const KEY_CODES = [
  "KeyZ", "KeyS", "KeyX", "KeyD", "KeyC", "KeyV", "KeyG", "KeyB", "KeyH", "KeyN", "KeyJ", "KeyM",
  "KeyQ", "Digit2", "KeyW", "Digit3", "KeyE", "KeyR", "Digit5", "KeyT", "Digit6", "KeyY", "Digit7", "KeyU", "KeyI",
];

export const fmUI = defineUI(fm, {
  views: {
    sound: { render: "./scope.js", label: "Sound" },
    algorithm: { render: "./algo.js", label: "Algorithm" },
    envelopes: { render: "./envpic.js", label: "Envelopes" },
    patch: { panel: "./panel.js", label: "Patch" },
  },
  controls: {
    key: { kind: "triggers", label: "keys", count: KEYS_COUNT, first: KEYS_FIRST, keys: KEY_CODES, midi: { notes: true } },
  },
  actions: { wav: { label: "Export .wav", module: "./wav.js", export: "exportWav", gives: "file" } },
  layout: split("row", [5, 4],
    split("column", [3, 2], "sound", tabs("algorithm", "envelopes")),
    split("column", [3, 1], "patch", "controls")),
});
