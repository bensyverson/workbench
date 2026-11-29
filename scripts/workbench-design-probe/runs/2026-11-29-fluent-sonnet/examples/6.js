// Patch bench: compare a fixed reference voice with your own copy of it.
// Both hear the same sequencer and the same hand-played notes.
// Cannot be said: a bench that adds another voice when the person asks for one.
import { client, ui } from "workbench";

export default client("Patch bench")
  .program("reference", "voice", "patch.js")
  .program("mine", "voice", "patch.js")
  .program("keys", "keys", "riff.js")
  .program("mixer", "mixer")
  .wire("keys.played", "reference.note")
  .wire("keys.played", "mine.note")
  .wire("reference.signal", "mixer.a")
  .wire("mine.signal", "mixer.b")
  .page(
    ui.row(
      ui.tabs(
        ui.column(
          ui.editor("mine").share(3),
          ui.problems("mine"),
          ui.resetText("mine").title("Back to the reference"),
        ).title("My patch"),
        ui.editor("reference").readOnly().title("Reference"),
        ui.column(
          ui.editor("keys").share(3),
          ui.view("keys.grid").share(2),
          ui.problems("keys"),
        ).title("Riff"),
      ),
      ui.column(
        ui.row(
          ui.column(
            ui.view("reference.face").title("Reference"),
            ui.value("reference.signal"),
          ),
          ui.column(
            ui.view("mine.face").title("Mine"),
            ui.value("mine.signal"),
          ),
        ).share(2),
        ui.row(
          ui.knob("reference.cutoff", "mine.cutoff"),
          ui.knob("reference.depth", "mine.depth"),
          // 60 assumes the voice package's note event is a pitch number.
          ui.send("reference.note", 60).title("C to reference"),
          ui.send("mine.note", 60).title("C to mine"),
        ),
        ui.tabs(
          ui.view("mixer.meter").title("Meter"),
          ui.log(),
        ),
        ui.knob("mixer.level"),
      ),
    ),
    ui.timeline(),
    ui.transport(),
  );
