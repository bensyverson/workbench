// 5. A player: the synth of 3 with nothing to edit.
import { client, from, to, row, column, view, knob, text } from "workbench/client";

export default client("Synth player")
  .program("lead", "voice", "./lead.voice")
  .program("pad", "voice", "./pad.voice")
  .program("bass", "voice", "./bass.voice")
  .program("keys", "keys", "./pattern.keys")
  .program("mixer", "mixer", "./desk.mixer")
  .wire(from("keys", "played"), to("lead", "note"))
  .wire(from("lead", "signal"), to("mixer", "a"))
  .wire(from("pad", "signal"), to("mixer", "b"))
  .wire(from("bass", "signal"), to("mixer", "c"))
  .starts("running")
  .page(
    column(
      row(view("grid"), view("meter")),
      knob("level").large(),
    ),
  )
  .whenBroken(text("Something went wrong"));
