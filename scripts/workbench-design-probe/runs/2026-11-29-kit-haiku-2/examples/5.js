import { page } from "../client.grammar.js";

// 5. A player: the synth of 3 with no text and no problems. The grid and the meter fill
// the page, with one large level knob. It runs as soon as the page opens; a broken run
// shows one line.
export default ($) => page("A player")
  .start("on open")
  .broken("Something went wrong")
  .knob("level", { label: "Level", size: "large" })
  .program("lead", "voice")
    .text("(starting text of lead)")
    .editable(false)
  .program("pad", "voice")
    .text("(starting text of pad)")
    .editable(false)
  .program("bass", "voice")
    .text("(starting text of bass)")
    .editable(false)
  .program("keys", "keys")
    .text("(starting text of keys)")
    .editable(false)
  .program("mixer", "mixer")
    .text("(starting text of mixer)")
    .editable(false)
    .bind("level", "level")
  .wire("keys", "played", "lead", "note")
  .wire("lead", "signal", "mixer", "a")
  .wire("pad", "signal", "mixer", "b")
  .wire("bass", "signal", "mixer", "c")
  .panel("meter", { view: "mixer" })
  .panel("grid", { view: "keys" })
  .layout({
    column: [
      { panel: "grid" },
      { row: [{ panel: "meter" }, { knob: "level" }] },
    ],
  });
