// @ts-nocheck: a leg's files import the kit by bare name and are judged by the trial's checker, not by tsc.
import { defineDialect, exact, list, struct } from "kit/define";
import { preview } from "./render.js";

// A phase-modulation synthesizer: operators wired as a graph, one-pole envelopes, voices as a state list. The run
// keeps which notes are held (a demand part: it steps when a note arrives); sound is rendered on demand by render.js.
export const synthDialect = defineDialect({
  name: "synth",
  numberType: "f64",
  text: (s) => `voices held: ${s.voices.map((v) => v.note).join(" ") || "none"}`,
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
  state: { voices: list(struct({ note: "f64", velocity: "f64", start: "f64" }), 8) },
  ports: {
    in: { note: { seam: "Event<{ note: f64, velocity: f64, on: bool }>", note: "a note on (on true) or off (on false); its number is a MIDI note" } },
    out: { waveform: { seam: "list<f64, 1024>", declared: (record) => preview(record), note: "1,024 samples of the patch's first phrase note, rendered from the Program with no run" } },
  },
});
