import { client } from "../client.grammar.js";

// A sound lab: a fixed reference voice against your own, one sequencer into both,
// a sub-mix feeding a main mix, and a curve to sketch on. Texts are placeholders.
export default ($) => client("Sound lab")
  .program("seq", "keys", { text: "(a pattern)" })
  .program("model", "voice", { text: "(the reference voice)", fixed: true })
  .program("mine", "voice", { text: "(a starting voice)" })
  .program("sub", "mixer", { text: "(a mix)" })
  .program("main", "mixer", { text: "(a mix)" })
  .program("sketch", "plot")
  .wire("seq.played", "model.note")
  .wire("seq.played", "mine.note")
  .wire("model.signal", "sub.a")
  .wire("mine.signal", "sub.b")
  .wire("sub.mix", "main.a")
  .wire("sketch.area", "main.b")
  .start("paused")
  .broken("The lab stopped. Reload to start again.")
  .screen({ columns: [
    { tabs: [
      { rows: [
        { editor: ["mine", "seq", "model"] },
        { tabs: [{ problems: ["mine", "seq"] }, { log: true }] },
        { reset: "mine", label: "Start my voice again" },
      ] },
      { rows: [{ editor: "sketch" }, { problems: "sketch" }, { view: "sketch.graph" }] },
      { editor: ["sub", "main"] },
    ] },
    { rows: [
      { columns: [{ view: "model.face" }, { view: "mine.face" }] },
      { knob: ["model.cutoff", "mine.cutoff"], label: "cutoff, both" },
      { columns: [{ knob: "model.depth" }, { knob: "mine.depth" }] },
      { view: "seq.grid" },
      { columns: [{ view: "sub.meter" }, { view: "main.meter" }, { readout: "main.mix", label: "out" }] },
      { columns: [{ knob: "main.level", large: true }, { knob: "sketch.zoom" }] },
      { transport: ["pause", "back", "slider", "restart"] },
    ] },
  ], sizes: [2, 3] });
