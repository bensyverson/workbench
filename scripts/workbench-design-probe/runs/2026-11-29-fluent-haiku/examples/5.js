// Example 5: player. Same synth, no text, no problems. Grid and meter fill the page;
// one large level knob. Runs on open. A broken run shows one line.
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

export default page("Player")
  .program("lead", "voice", LEAD)
  .program("pad", "voice", PAD)
  .program("bass", "voice", BASS)
  .program("keys", "keys", KEYS)
  .program("mixer", "mixer", MIXER)
  .connect("keys.played", "lead.note")
  .connect("lead.signal", "mixer.a")
  .connect("pad.signal", "mixer.b")
  .connect("bass.signal", "mixer.c")
  .show("grid", "keys", "grid")
  .show("meter", "mixer", "meter")
  .knob("level", "mixer.level", {label: "Level", size: "large"})
  .start("running")
  .onBreak("Something went wrong")
  .layout(column(
    weight(3, "grid"),
    weight(2, "meter"),
    "level"
  ));
