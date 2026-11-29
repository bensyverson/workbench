// Example 6: one of my own. A playable voice with buttons that send notes and set knobs,
// a face, a readout, and a log. It uses buttons with action lists, which the other five do not.
//
// Cannot say in this language (see REPORT.md section 5): show the log only while the
// readout is above 0.5, or draw two programs' graphs on one set of axes.
const LEAD = `wave saw
on note n: pitch = n
signal = lowpass(osc(saw, pitch), cutoff, depth)`;

export default page("Sing")
  .program("lead", "voice", LEAD)
  .show("face", "lead", "face")
  .knob("cutoff", "lead.cutoff", {label: "Cutoff"})
  .knob("depth", "lead.depth")
  .readout("out", "lead.signal", {label: "Output"})
  .button("tap-c", "C", send("lead.note", 60))
  .button("tap-g", "G", send("lead.note", 67))
  .button("bright", "Bright", set("lead.cutoff", 900), set("lead.depth", 0.9))
  .button("dark", "Dark", set("lead.cutoff", 200), set("lead.depth", 0.1))
  .log("log")
  .transport("transport")
  .layout(row(
    column("face", "cutoff", "depth", row("tap-c", "tap-g"), row("bright", "dark")),
    column("out", "log", "transport")
  ));
