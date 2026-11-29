// A player: the synth with nothing to read or edit.
import { client, program, wire, row, column, view, knob } from "workbench";
import voicePackage from "voice";
import keysPackage from "keys";
import mixerPackage from "mixer";

const lead = program(voicePackage, { name: "lead", file: "lead.voice" });
const pad = program(voicePackage, { name: "pad", file: "pad.voice" });
const bass = program(voicePackage, { name: "bass", file: "bass.voice" });
const keys = program(keysPackage, { name: "keys", file: "song.keys" });
const mixer = program(mixerPackage, { name: "mixer", file: "desk.mixer" });

export default client({
  start: "running",
  broken: "Something went wrong",
  wires: [
    wire(keys.output.played, lead.input.note),
    wire(lead.output.signal, mixer.input.a),
    wire(pad.output.signal, mixer.input.b),
    wire(bass.output.signal, mixer.input.c),
  ],
  page: column(
    row(view(keys.view.grid), view(mixer.view.meter)),
    knob(mixer.knob.level, { label: "Level", size: "large" }),
  ),
});
