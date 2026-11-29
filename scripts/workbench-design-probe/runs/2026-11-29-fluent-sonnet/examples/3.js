import { client, ui } from "workbench";

export default client("Synth")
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
  .page(
    ui.row(
      ui.tabs(
        ui.editor("lead"),
        ui.editor("pad"),
        ui.editor("bass"),
        ui.editor("keys"),
        ui.editor("mixer"),
      ),
      ui.column(
        ui.row(ui.view("lead.face"), ui.knob("lead.cutoff")),
        ui.row(ui.view("pad.face"), ui.knob("pad.cutoff")),
        ui.row(ui.view("bass.face"), ui.knob("bass.cutoff")),
        ui.view("mixer.meter"),
        ui.knob("lead.depth", "pad.depth", "bass.depth"),
      ),
    ).share(3),
    ui.view("keys.grid"),
    ui.transport(),
  );
