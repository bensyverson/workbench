// A synth: three voices, a step sequencer and a mixer.
import { client, program, wire, row, column, panel, tabs, editor, view, knob, runControls } from "workbench";
import voicePackage from "voice";
import keysPackage from "keys";
import mixerPackage from "mixer";

const lead = program(voicePackage, { name: "lead", file: "lead.voice" });
const pad = program(voicePackage, { name: "pad", file: "pad.voice" });
const bass = program(voicePackage, { name: "bass", file: "bass.voice" });
const keys = program(keysPackage, { name: "keys", file: "song.keys" });
const mixer = program(mixerPackage, { name: "mixer", file: "desk.mixer" });

export default client({
  wires: [
    wire(keys.output.played, lead.input.note),
    wire(lead.output.signal, mixer.input.a),
    wire(pad.output.signal, mixer.input.b),
    wire(bass.output.signal, mixer.input.c),
  ],
  page: column(
    row(
      tabs(editor(lead), editor(pad), editor(bass), editor(keys), editor(mixer)),
      column(
        panel("Lead", row(view(lead.view.face), knob(lead.knob.cutoff))),
        panel("Pad", row(view(pad.view.face), knob(pad.knob.cutoff))),
        panel("Bass", row(view(bass.view.face), knob(bass.knob.cutoff))),
        view(mixer.view.meter),
      ),
    ),
    view(keys.view.grid),
    row(
      knob([lead.knob.depth, pad.knob.depth, bass.knob.depth], { label: "Depth" }),
      runControls(),
    ),
  ),
});
