import { workbench, page } from "kit/workbench";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";
import { transport } from "transport";

export default () => {
  const lead = tone("lead").wave("saw");
  const bass = tone("bass").wave("sine");
  const drumKit = drums("drumkit")
    .pad("kick", { decay: 0.4 })
    .pad("snare", { decay: 0.2 })
    .pad("hat", { decay: 0.05 });

  const seq = loops("sequencer")
    .plays(lead)
    .plays(bass)
    .plays(drumKit)
    .ring("main", { beats: 8 })
    .mark("main", lead.in.note, { pitch: 60, velocity: 1 }, { at: 0 })
    .mark("main", drumKit.in.hit, { drum: "kick" }, { at: 2 })
    .mark("main", bass.in.note, { pitch: 36, velocity: 1 }, { at: 4 })
    .mark("main", drumKit.in.hit, { drum: "snare" }, { at: 6 });

  const bar = transport("bar").bar({ beats: 8, at: 0 });

  return workbench("studio")
    .part(seq)
    .part(lead)
    .part(bass)
    .part(drumKit)
    .part(bar)
    // the drums hear their hits one step late
    .wire(seq.out.sends.drumkit.hit, drumKit.in.hit, { delay: true })
    // every other mark's send goes where it names, including marks added later
    .wireEach(seq.out.sends)
    // on purpose: what the marks send to the second tone goes nowhere
    .leave(seq.out.sends.bass.note)
    // the tempo control on the page sets the transport's tempo
    .wire(page.out.tempo, bar.in.tempo)
    // one time axis: the bar's beat 0 and extent onto the roll's
    .edge(bar.frame.bar, seq.frame.roll, "stretch")
    .show({
      dir: "row",
      items: [
        { share: 3, cell: { stack: [seq.view.marks, bar.view.playhead] } },
        { share: 1, cell: { tabs: ["controls", "readouts"] } },
      ],
    });
};
