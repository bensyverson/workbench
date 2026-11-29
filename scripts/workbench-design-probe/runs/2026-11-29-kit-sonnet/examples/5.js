import { client } from "../client.grammar.js";

export default ($) => client("player")
  .program("lead", "voice", "lead.voice")
  .program("pad", "voice", "pad.voice")
  .program("bass", "voice", "bass.voice")
  .program("seq", "keys", "seq.keys")
  .program("mix", "mixer", "mix.mixer")
  .wire("seq.played", "lead.note")
  .wire("lead.signal", "mix.a")
  .wire("pad.signal", "mix.b")
  .wire("bass.signal", "mix.c")

  .view("grid", "seq.grid")
  .view("meter", "mix.meter")
  .knob("level", "mix.level")
  .large("level")
  .column("main", "grid", "meter", "level")
  .page("main")
  .opens("running")
  .whenBroken("Something went wrong");
