import { defineDialect, list, struct } from "kit/define";

// No lambdas: an FM patch is data. The state holds a copy of the patch (for the views), the
// phrase, and the voices a person is playing; samples are never state (render.js makes them).
export const fmDialect = defineDialect({
  name: "fm",
  state: {
    name: "str",    // the Program's name: the views build `arg.<name>...` edit targets from it
    settings: struct({ sampleRate: "f64", voices: "f64", bits: "f64", gain: "f64", transpose: "f64", stretch: "f64", probe: "f64", window: "f64" }),
    count: "f64",   // notes played so far, so a voice has an age that never repeats
    voices: list(struct({ note: "f64", velocity: "f64", held: "bool", age: "f64" }), 16),
    ops: list(struct({ name: "str", ratio: "f64", level: "f64", feedback: "f64", detune: "f64", fixed: "f64", vel: "f64", heard: "bool", env: "str" }), 8),
    envs: list(struct({ name: "str", attack: "f64", decay: "f64", sustain: "f64", release: "f64" }), 8),
    mods: list(struct({ from: "str", to: "str", amount: "f64" }), 16),
    phrase: list(struct({ note: "f64", velocity: "f64", start: "f64", duration: "f64" }), 32),
  },
  ports: {
    in: {
      key: {
        seam: "Event<{ index: f64, on: bool, velocity: f64 }>",
        note: "A key on or off: the note is the keyboard's first note plus index; a key on past the voices param steals the oldest voice.",
        delivery: "reliable",
      },
    },
  },
  text(state) {
    const ops = state.ops.map((o) => `${o.name}${o.heard ? "*" : ""} x${o.ratio}`).join(" ");
    const mods = state.mods.map((m) => `${m.from}>${m.to}@${m.amount}`).join(" ");
    const voices = state.voices.map((v) => v.note + (v.held ? "" : "~")).join(" ");
    return `fm ${state.name}: ops ${ops} | mod ${mods || "none"} | voices [${voices}]`;
  },
});
