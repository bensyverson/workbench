import { client, ui } from "workbench";

export default client("Synth player")
  .program("lead", "voice", "lead.js")
  .program("pad", "voice", "pad.js")
  .program("bass", "voice", "bass.js")
  .program("keys", "keys", "keys.js")
  .program("mixer", "mixer", "mixer.js")
  .wire("keys.played", "lead.note")
  .wire("lead.signal", "mixer.a")
  .wire("pad.signal", "mixer.b")
  .wire("bass.signal", "mixer.c")
  .autoplay()
  .whenBroken("Something went wrong")
  .page(
    ui.row(
      ui.view("keys.grid").share(3),
      ui.view("mixer.meter"),
    ),
    ui.knob("mixer.level").large(),
  );
