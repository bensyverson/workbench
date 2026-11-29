import { page } from "../client.grammar.js";

// 3. A synth: three voices (lead, pad, bass), a keys sequencer that plays the lead only,
// and a mixer. One depth knob drives all three voices; each voice has its own cutoff.
export default ($) => page("A synth")
  .start("on open")
  .knob("depth", { label: "Depth" })
  .knob("leadCutoff", { label: "Lead cutoff" })
  .knob("padCutoff", { label: "Pad cutoff" })
  .knob("bassCutoff", { label: "Bass cutoff" })
  .knob("level", { label: "Level" })
  .program("lead", "voice")
    .text("(starting text of lead)")
    .editable(true)
    .bind("depth", "depth")
    .bind("cutoff", "leadCutoff")
  .program("pad", "voice")
    .text("(starting text of pad)")
    .editable(true)
    .bind("depth", "depth")
    .bind("cutoff", "padCutoff")
  .program("bass", "voice")
    .text("(starting text of bass)")
    .editable(true)
    .bind("depth", "depth")
    .bind("cutoff", "bassCutoff")
  .program("keys", "keys")
    .text("(starting text of keys)")
    .editable(true)
  .program("mixer", "mixer")
    .text("(starting text of mixer)")
    .editable(true)
    .bind("level", "level")
  .wire("keys", "played", "lead", "note")
  .wire("lead", "signal", "mixer", "a")
  .wire("pad", "signal", "mixer", "b")
  .wire("bass", "signal", "mixer", "c")
  .panel("editor", { editor: ["lead", "pad", "bass", "keys", "mixer"] })
  .panel("leadFace", { view: "lead" })
  .panel("padFace", { view: "pad" })
  .panel("bassFace", { view: "bass" })
  .panel("meter", { view: "mixer" })
  .panel("grid", { view: "keys" })
  .panel("time", { time: "run" })
  .layout({
    column: [
      { row: [
        { panel: "editor" },
        { column: [
          { row: [{ panel: "leadFace" }, { knob: "leadCutoff" }] },
          { row: [{ panel: "padFace" }, { knob: "padCutoff" }] },
          { row: [{ panel: "bassFace" }, { knob: "bassCutoff" }] },
          { row: [{ panel: "meter" }, { knob: "level" }] },
          { knob: "depth" },
        ] },
      ] },
      { panel: "grid" },
      { panel: "time" },
    ],
  });
