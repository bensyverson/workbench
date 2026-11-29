import { client } from "../client.grammar.js";

// 6. One of my own: a mixing desk for a lesson. Two sequencers each play a voice of
// their own; a locked reference voice plays along with the first. The person edits
// the two voices and one sequencer, compares the faces, and watches the mix.
export default ($) => client("desk")
  .uses("voice", { views: ["face"], knobs: ["cutoff", "depth"], inputs: { note: "event" }, outputs: { signal: "value" } })
  .uses("keys", { views: ["grid"], outputs: { played: "event" } })
  .uses("mixer", { views: ["meter"], knobs: ["level"], inputs: { a: "value", b: "value", c: "value" }, outputs: { mix: "value" } })
  .program("reference", "voice", { text: "saw", locked: true })
  .program("mine", "voice", { text: "sine" })
  .program("drone", "voice", { text: "square" })
  .program("tune", "keys", { text: "c e g e", locked: true })
  .program("beat", "keys", { text: "c . c ." })
  .program("mix", "mixer", { text: "a + b + c", locked: true })
  .wire("tune.played", "reference.note")
  .wire("tune.played", "mine.note")
  .wire("beat.played", "drone.note")
  .wire("reference.signal", "mix.a")
  .wire("mine.signal", "mix.b")
  .wire("drone.signal", "mix.c")
  .start("paused")

  // left: the texts (the locked ones can be read, not changed), with problems, log and status in tabs
  .editor("texts", "mine", "drone", "beat", "reference", "tune")
  .problems("problems", "mine", "drone", "beat")
  .log("log")
  .status("state")
  .tabs("notes", "problems", "log", "state")
  .reset("resetMine", "mine")
  .reset("resetDrone", "drone")
  .reset("resetBeat", "beat")
  .row("resets", "resetMine", "resetDrone", "resetBeat")
  .column("left", "texts", "notes", "resets")
  .weight("texts", 5)
  .weight("notes", 2)

  // middle: the reference's face and mine share a place, so they can be flipped between
  .view("referenceFace", "reference.face")
  .view("mineFace", "mine.face")
  .tabs("compare", "referenceFace", "mineFace")
  .view("droneFace", "drone.face")
  .knob("tone", "reference.cutoff", "mine.cutoff")
  .knob("droneTone", "drone.cutoff")
  .knob("depth", "reference.depth", "mine.depth", "drone.depth")
  .row("tones", "tone", "droneTone", "depth")
  .column("middle", "compare", "droneFace", "tones")
  .weight("compare", 3)
  .weight("droneFace", 3)

  // right: the two grids in tabs, the meter, its number and the level
  .view("tuneGrid", "tune.grid")
  .view("beatGrid", "beat.grid")
  .tabs("grids", "tuneGrid", "beatGrid")
  .view("meter", "mix.meter")
  .readout("mixNow", "mix.mix")
  .knob("level", "mix.level")
  .row("out", "meter", "mixNow", "level")
  .weight("meter", 3)
  .column("right", "grids", "out")

  .row("desk", "left", "middle", "right")
  .transport("time", "pause", "back", "slider", "restart")
  .column("main", "desk", "time")
  .weight("desk", 8)
  .page("main")

  // when the run breaks: one line, the state, and a way back
  .message("oops", "The run broke. Step back, or start over.")
  .status("brokenState")
  .transport("recover", "back", "restart")
  .column("broken", "oops", "brokenState", "recover")
  .whenBroken("broken");
