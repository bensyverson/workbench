import { client } from "../client.grammar.js";

// 5. A player: the synth of 3 with no text and no problems.
export default ($) => client("player")
  .uses("voice", { views: ["face"], knobs: ["cutoff", "depth"], inputs: { note: "event" }, outputs: { signal: "value" } })
  .uses("keys", { views: ["grid"], outputs: { played: "event" } })
  .uses("mixer", { views: ["meter"], knobs: ["level"], inputs: { a: "value", b: "value", c: "value" }, outputs: { mix: "value" } })
  .program("lead", "voice", { text: "saw", locked: true })
  .program("pad", "voice", { text: "sine", locked: true })
  .program("bass", "voice", { text: "square", locked: true })
  .program("seq", "keys", { text: "c e g e", locked: true })
  .program("mix", "mixer", { text: "a + b + c", locked: true })
  .wire("seq.played", "lead.note")
  .wire("lead.signal", "mix.a")
  .wire("pad.signal", "mix.b")
  .wire("bass.signal", "mix.c")
  .start("running")

  .view("grid", "seq.grid")
  .view("meter", "mix.meter")
  .knob("level", "mix.level")
  .row("main", "grid", "meter", "level")
  .weight("grid", 2)
  .page("main")

  .message("oops", "Something went wrong")
  .whenBroken("oops");
