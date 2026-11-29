import { defineDialect, exact } from "kit/define";

// An FM synth voice (a trial fixture, not a founding example): it holds the last note it was sent and a modulation
// depth, and offers its signal. Its face is a panel in its own frame, so another part's view can be placed on it.
export const voiceDialect = defineDialect({
  name: "voice",
  numberType: "f64",
  text: (s) => `pitch ${s.pitch} level ${s.level} depth ${s.depth} signal ${s.signal}`,
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} }, In: { label: "the inputs (inp)", members: {} } },
  globals: { $: "Params", inp: "In" },
  inputs: { object: "In", name: "inp" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const params = {};
    for (const n of Object.keys(program.params ?? {})) params[n] = "f64";
    return { objects: { Params: { members: params } } };
  },
  state: { pitch: "f64", level: "f64", depth: "f64", notes: "f64", signal: "f64" },
  frames: { face: { dims: 2, note: "the face panel, in panel units", extent: () => ({ min: [0, 0], max: [120, 80] }) } },
  ports: {
    in: {
      note: { seam: "Event<{ pitch: f64, level: f64 }>", note: "a note to sound: its pitch in semitones and its level from 0 to 1" },
      depth: { seam: "Event<{ value: f64 }>", note: "the modulation depth, 0 to 10" },
    },
    out: { signal: { seam: "f64", from: "signal", note: "the voice's signal now" } },
  },
});
