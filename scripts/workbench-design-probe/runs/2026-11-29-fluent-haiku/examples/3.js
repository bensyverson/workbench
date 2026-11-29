// Example 3: a synth. Keys drives the lead; three voices mix into one mixer.
// Program texts are illustrative only.
const LEAD = `wave saw
on note n: pitch = n
signal = lowpass(osc(saw, pitch), cutoff, depth)`;

const PAD = `wave square
signal = lowpass(osc(square, 220), cutoff, depth)`;

const BASS = `wave saw
signal = lowpass(osc(saw, 55), cutoff, depth)`;

const KEYS = `steps 8
pattern 1 0 1 1 0 0 1 0
tempo 120
play 60 when pattern`;

const MIXER = `mix = (a + b + c) * level`;

export default page("Synth")
  .program("lead", "voice", LEAD)
  .program("pad", "voice", PAD)
  .program("bass", "voice", BASS)
  .program("keys", "keys", KEYS)
  .program("mixer", "mixer", MIXER)
  .connect("keys.played", "lead.note")
  .connect("lead.signal", "mixer.a")
  .connect("pad.signal", "mixer.b")
  .connect("bass.signal", "mixer.c")
  .editor("editor", ["lead", "pad", "bass", "keys", "mixer"])
  .show("lead-face", "lead", "face")
  .show("pad-face", "pad", "face")
  .show("bass-face", "bass", "face")
  .show("meter", "mixer", "meter")
  .show("grid", "keys", "grid")
  .knob("depth", ["lead.depth", "pad.depth", "bass.depth"], {label: "Depth"})
  .knob("lead-cutoff", "lead.cutoff", {label: "Cutoff"})
  .knob("pad-cutoff", "pad.cutoff", {label: "Cutoff"})
  .knob("bass-cutoff", "bass.cutoff", {label: "Cutoff"})
  .knob("level", "mixer.level", {label: "Level"})
  .transport("transport")
  .layout(column(
    row(
      "editor",
      column(
        row("lead-face", "lead-cutoff"),
        row("pad-face", "pad-cutoff"),
        row("bass-face", "bass-cutoff"),
        "meter",
        "level",
        "depth"
      )
    ),
    "grid",
    "transport"
  ));
