const lead = program("lead", "voice", {
  text: `osc saw
attack 0.05`,
});
const pad = program("pad", "voice", {
  text: `osc sine
attack 0.6`,
});
const bass = program("bass", "voice", {
  text: `osc square
attack 0.01`,
});
const keys = program("keys", "keys", {
  text: `tempo 120
notes C4 E4 G4 E4`,
});
const mix = program("mix", "mixer", {
  text: `gain a 1
gain b 0.6
gain c 0.4`,
});

wire(keys.out("played"), lead.in("note"));
wire(lead.out("signal"), mix.in("a"));
wire(pad.out("signal"), mix.in("b"));
wire(bass.out("signal"), mix.in("c"));

page(
  column(
    weight(3, keys.view("grid")),
    weight(2, mix.view("meter")),
    big(mix.knob("level")),
  ),
  { autoStart: true, onBreak: "Something went wrong" },
);
