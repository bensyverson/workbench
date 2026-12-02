import { defineDialect, list, struct } from "kit/define";

// No lambdas: an FM patch is data. The run's state holds what a person plays (the voices)
// and a copy of the patch for the views; samples are never state (render.js makes them).
export const fmDialect = defineDialect({
  name: "fm",
  state: {
    count: "f64",   // notes seen so far, so a voice has an age that never repeats
    voices: list(struct({ note: "f64", velocity: "f64", held: "bool", age: "f64" }), 16),
    ops: list(struct({ name: "str", ratio: "f64", level: "f64", feedback: "f64", heard: "bool", env: "str" }), 8),
    envs: list(struct({ name: "str", attack: "f64", decay: "f64", sustain: "f64", release: "f64" }), 8),
    mods: list(struct({ from: "str", to: "str" }), 16),
    phrase: list(struct({ note: "f64", velocity: "f64", start: "f64", duration: "f64" }), 64),
  },
  ports: {
    in: {
      note: {
        seam: "Event<{ note: f64, velocity: f64, on: bool }>",
        note: "A note on (on is true) or off (false); a note on past the voices param steals the oldest voice.",
        delivery: "reliable",
      },
    },
  },
  text(state) {
    const ops = state.ops.map((o) => `${o.name}${o.heard ? "*" : ""} x${o.ratio}`).join(" ");
    const mods = state.mods.map((m) => `${m.from}>${m.to}`).join(" ");
    const voices = state.voices.map((v) => v.note + (v.held ? "" : "~")).join(" ");
    return `fm: ops ${ops} | mod ${mods || "none"} | voices [${voices}]`;
  },
});
