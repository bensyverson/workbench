import { client } from "../client.grammar.js";

export default ($) => client("Synth")
  .program("lead", "voice")
  .program("pad", "voice")
  .program("bass", "voice")
  .program("seq", "keys")
  .program("desk", "mixer")
  .wire("seq.played", "lead.note")
  .wire("lead.signal", "desk.a")
  .wire("pad.signal", "desk.b")
  .wire("bass.signal", "desk.c")
  .start("running")
  .screen({ rows: [
    { columns: [
      { editor: ["lead", "pad", "bass", "seq", "desk"] },
      { rows: [
        { columns: [{ view: "lead.face" }, { knob: "lead.cutoff" }] },
        { columns: [{ view: "pad.face" }, { knob: "pad.cutoff" }] },
        { columns: [{ view: "bass.face" }, { knob: "bass.cutoff" }] },
        { view: "desk.meter" },
      ] },
    ] },
    { view: "seq.grid" },
    { columns: [
      { knob: ["lead.depth", "pad.depth", "bass.depth"], label: "depth" },
      { transport: ["pause", "back"] },
    ] },
  ], sizes: [6, 2, 1] });
