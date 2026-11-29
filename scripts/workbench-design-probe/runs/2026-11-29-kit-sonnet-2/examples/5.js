import { client } from "../client.grammar.js";

// The texts are placeholders: no editor shows them, so each program must bring its own.
export default ($) => client("Player")
  .program("lead", "voice", { text: "(the program)" })
  .program("pad", "voice", { text: "(the program)" })
  .program("bass", "voice", { text: "(the program)" })
  .program("seq", "keys", { text: "(the program)" })
  .program("desk", "mixer", { text: "(the program)" })
  .wire("seq.played", "lead.note")
  .wire("lead.signal", "desk.a")
  .wire("pad.signal", "desk.b")
  .wire("bass.signal", "desk.c")
  .start("running")
  .broken("Something went wrong")
  .screen({ rows: [
    { view: "seq.grid" },
    { columns: [
      { view: "desk.meter" },
      { knob: "desk.level", label: "level", large: true },
    ] },
  ] });
