// 3. A synth: three voices, a sequencer that plays the lead, and a mixer.
import { client, from, to, row, column, editor, view, knob, transport } from "workbench/client";

export default client("Synth")
  .program("lead", "voice", "./lead.voice")
  .program("pad", "voice", "./pad.voice")
  .program("bass", "voice", "./bass.voice")
  .program("keys", "keys", "./pattern.keys")
  .program("mixer", "mixer", "./desk.mixer")
  .wire(from("keys", "played"), to("lead", "note"))
  .wire(from("lead", "signal"), to("mixer", "a"))
  .wire(from("pad", "signal"), to("mixer", "b"))
  .wire(from("bass", "signal"), to("mixer", "c"))
  .page(
    column(
      row(
        editor(),
        column(
          row(view("face").of("lead"), knob("cutoff").of("lead")),
          row(view("face").of("pad"), knob("cutoff").of("pad")),
          row(view("face").of("bass"), knob("cutoff").of("bass")),
          view("meter"),
          row(knob("depth").of("lead", "pad", "bass"), transport()),
        ),
      ).grow(3),
      view("grid"),
    ),
  );
