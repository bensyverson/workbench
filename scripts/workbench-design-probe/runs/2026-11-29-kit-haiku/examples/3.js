import { client } from "../client.grammar.js";

// Fits in part. Left out: each voice's cutoff sits beside its face. A pane's arrangement is
// one list in one direction, so here each cutoff sits under its face instead.
// REFUSED: each voice's cutoff beside its own face; a pane arranges one list in one direction, so the cutoff sits under its face.

export default ($) =>
  client("synth")
    .use("voice")
    .use("keys")
    .use("mixer")
    .program("lead", "voice")
      .text("note ramp")
      .editable(true)
    .program("pad", "voice")
      .text("note hold")
      .editable(true)
    .program("bass", "voice")
      .text("note low")
      .editable(true)
    .program("keys", "keys")
      .text("step 1 0 1 0")
      .editable(true)
    .program("mix", "mixer")
      .text("level 0.8")
      .editable(true)
    .feed("keys.played", "lead.note")
    .feed("lead.signal", "mix.a")
    .feed("pad.signal", "mix.b")
    .feed("bass.signal", "mix.c")
    .knob("depth", { min: 0, max: 1, value: 0.5 })
    .drive("depth", ["lead.depth", "pad.depth", "bass.depth"])
    .pane("editors", { side: "left", arrange: "tabs", show: ["lead.editor", "pad.editor", "bass.editor", "keys.editor", "mix.editor"] })
    .pane("voices", { side: "right", arrange: "column", show: ["depth", "lead.face", "lead.cutoff", "pad.face", "pad.cutoff", "bass.face", "bass.cutoff", "mix.meter"] })
    .pane("bottom", { side: "bottom", arrange: "row", show: ["keys.grid", "transport"] })
    .transport("pause-and-scrub");
