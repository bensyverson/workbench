// A sound lab: compare an original voice (A) with your version (B) on the same notes.
import {
  client, program, wire, row, column, panel, tabs, editor, view, problems, log,
  knob, readout, sendButton, resetTextButton, restartButton, runControls, timeSlider,
} from "workbench";
import voicePackage from "voice";
import keysPackage from "keys";
import mixerPackage from "mixer";

const original = program(voicePackage, { name: "original", file: "lead.voice" });
const mine = program(voicePackage, { name: "mine", file: "lead.voice" });
const keys = program(keysPackage, { name: "keys", file: "song.keys" });
const mixer = program(mixerPackage, { name: "mixer", file: "ab.mixer" });

export default client({
  start: "paused",
  wires: [
    wire(keys.output.played, original.input.note),
    wire(keys.output.played, mine.input.note),
    wire(original.output.signal, mixer.input.a),
    wire(mine.output.signal, mixer.input.b),
  ],
  page: column(
    tabs(
      panel("Compare",
        row(
          panel("A: original",
            editor(original, { readOnly: true }),
            view(original.view.face),
            readout(original.output.signal, { label: "Signal A" }),
          ),
          panel("B: mine",
            editor(mine),
            view(mine.view.face),
            readout(mine.output.signal, { label: "Signal B" }),
            resetTextButton(mine, { label: "Back to the original" }),
          ),
        ),
        row(
          knob([original.knob.cutoff, mine.knob.cutoff], { label: "Cutoff (both)" }),
          knob([original.knob.depth, mine.knob.depth], { label: "Depth (both)" }),
          sendButton([original.input.note, mine.input.note], { label: "Test note", send: { pitch: 60 } }),
        ),
      ),
      panel("Notes and mix",
        row(editor(keys), view(keys.view.grid)),
        row(editor(mixer), view(mixer.view.meter)),
        row(knob(mixer.knob.level), readout(mixer.output.mix)),
      ),
    ),
    tabs(problems([mine, keys, mixer]), log()),
    row(runControls(), restartButton(), timeSlider()),
  ),
});
