# REPORT

## Difficulty

3 of 5. The file built and ran clean on the first try, and every wire is one line, but the "one time axis" requirement cannot be met with these packages as given (see "What I wanted to write and could not"), and I could not see the picture (no browser here).

## What I wrote and why

File: `workbench.js` (the only file I wrote). Packages are used as given; I did not open their source, only their READMEs and `wb show`.

- `import { workbench, page } from "kit/workbench";` and `import { loops } from "loops"` (and `tone`, `drums`, `transport`): the task's rule is that the file imports `kit/workbench` and the packages by name, nothing else.
- `const lead = tone("lead").wave("saw")`, `const bass = tone("bass").wave("sine")`: the two tones, each a Program named for its role. Names are JavaScript identifiers as the workbench README requires for part names.
- `const drumKit = drums("drumkit").pad("kick", { decay: 0.4 }).pad("snare", …).pad("hat", …)`: one pad per drum name the seam allows. Decay values are my choice; the drums README says `<seconds>`.
- `const seq = loops("sequencer").plays(lead).plays(bass).plays(drumKit).ring("main", { beats: 8 })`: the sequencer holds the three instruments and one 8-beat ring. The ring is named by text because loops offers no handle for a ring.
- Four marks, `.mark("main", <instrument>.in.<input>, { … }, { at: <beat> })`: lead note at beat 0, kick at 2, bass note at 4, snare at 6. Each mark names its target by the instrument's handle (`lead.in.note`, `drumKit.in.hit`, `bass.in.note`), so the kit checks it, not a string. Mark values include `velocity: 1` explicitly (see guesses).
- `const bar = transport("bar").bar({ beats: 8, at: 0 })`: same 8 beats as the ring; playhead starts at 0.
- `.part(seq).part(lead).part(bass).part(drumKit).part(bar)`: every held Program that I wire or whose view I show is handed to `.part`, as the workbench README requires. The sequencer's `.plays` Programs are parts too, because `.leave` and `.wire` name their members.
- `.wire(seq.out.sends.drumkit.hit, drumKit.in.hit, { delay: true })`: the one exception the task names. `delay: true` is the only option the kit offers that holds an Event wire back.
- `.wireEach(seq.out.sends)`: every other member of the `sends` family (currently the lead's note) is wired to the input it names. A later mark for any input already held by a part is wired with no new line. This is the "should not have to write another line" requirement.
- `.leave(seq.out.sends.bass.note)`: the second tone's sends go nowhere, on purpose. `.leave` is the kit's call for a member that goes nowhere, and it also keeps `wireEach` from wiring it.
- `.wire(page.out.tempo, bar.in.tempo)`: the page's tempo Control (declared by transport) reaches the transport's tempo input. `page.out.tempo` is the page's handle for a Control; I did not write it as text.
- `.edge(bar.frame.bar, seq.frame.roll, "stretch")`: the only way the kit lets the playhead's frame (beats in x, 0–1 in y) be placed over the roll's frame (beats in x, rows in y). `"stretch"` maps min to min and max to max per axis, so x maps beat 0 to beat 0 and y spans every row; `"fit"` would keep the aspect and leave the rows short.
- `.show({ dir: "row", items: [ { share: 3, cell: { stack: [seq.view.marks, bar.view.playhead] } }, { share: 1, cell: { tabs: ["controls", "readouts"] } } ] })`: two columns. The wide one is the stack: marks at the bottom (the first item), playhead over it. The narrow one is tabs, so one generated view shows at a time. Share 3:1 is my choice.

Check output: `./check.sh` reports 0 errors; `wb run` plays 4 seconds with no errors; `wb run --tap` showed the lead's note on `sends.lead.note` at T=0, the drum hits on `sends.drumkit.hit`, nothing on `sends.bass.note` (left). The drum mark at beat 2 pushed at T=1/2 and the drum counted three hits by T=3. The lead counted two notes by T=3.

The check's own last line says `G004: there is no REPORT.md`; that is this file.

## Where the pages made me guess

1. Workbench README, `delay`: "`delay: true` | the consumer reads the previous instant's snapshot, which breaks a loop of wires (S115). On an Event wire the consumer takes only records stamped before its instant." The task says the drums "receives its hits one step late". I took `delay: true` to be that. I did not measure the drums' lateness against a drum step; I only saw the record pushed at T=1/2 and three hits by T=3.
2. Loops README: "Its clock ticks: it steps on its own, four times a second, and each mark plays on its beat of each turn of its ring." It does not say that one step is one beat. I measured it: the kick at beat 2 was pushed at T=1/2, so the sequencer moves 4 beats a second. I took that as its rate.
3. Tone README: "`pitch: f64`" has no unit. I used MIDI-style note numbers (60, 36) as my guess.
4. Loops README, `.mark`: "`{ <the values to send> }`". It does not say whether a defaulted field (`velocity: f64 = 1`) may be left out of a mark. I wrote `velocity: 1` in both marks.
5. Drums README: "`drums("<name>").pad("<kick | snare | hat>", { decay: <seconds> })`". It does not say whether every drum needs a pad, or whether a pad may repeat. I declared all three.
6. Transport README, frame `bar`: "x in beats from the bar's first beat, y from 0 at the top to 1 at the bottom." It says nothing about the bar's extent in x. I assumed it spans 0 to 8, the same as the roll (the roll's extent is "0 to its longest ring's beats" in the loops README). `wb show` does not print frame extents, and the run JSON has no frame list, so I could not confirm this.
7. Workbench README, `"stretch"`: "maps `<a>`'s extent onto `<b>`'s with a scale per axis". I chose this direction (bar onto roll) because the playhead is the thing drawn over the marks; the README does not say which direction is preferred.
8. Workbench README, the page tree: "`{ tabs: [<cell>, …] }`" and the generated view names. The README lists the generated names but does not say which of them the narrow column should show; I chose `controls` and `readouts`, which are the two the task names.
9. `wb run --at 1` printed `read at T=1`, and the transport's `bar.beat` read 2.125, not 2.0, at tempo 120; at `--at 0.5` it read 1.125. The pages do not say what the extra 0.125 is (I guess a tick offset). Not a tool message that misled me, but a value I could not explain.

No tool message misled me. `wb show` and `wb run` said what they did.

## What I wrote as text

- The ring name `"main"` in `.ring` and `.mark`: loops offers no handle for a ring, so a name is all it takes.
- The drum names `"kick"`, `"snare"`, and the marks' record values (`{ drum: "kick" }`, `{ pitch: 60, velocity: 1 }`): these are record values in the seam, not handles.
- `"saw"`, `"sine"`: the tone's `wave` takes text (the tone README gives them as text).
- `"stretch"`: an edge word the kit offers as text.
- `"controls"`, `"readouts"`: generated views, named by the kit as text (the workbench README lists them as the words `"<generated view>"` takes).
- `{ dir: "row" }`, `share`, `items`, `tabs`, `stack`: the page tree's own keys.
- `"drumkit"`, `"sequencer"`, `"bar"`, `"studio"`, `"lead"`, `"bass"`: Program names, as their openings require.

## What I wanted to write and could not

1. **The tempo reaching the marks.** The task asks for the tempo set from the page, and for one time axis. The transport's tempo reaches only the transport's own playhead. The sequencer has no tempo input, so its marks play at its own 4 beats a second whatever the tempo. At the transport's default 120 bpm the playhead moves at 2 beats a second, half the marks' rate: after 2 seconds the sequencer read beat 9 and the transport read 4.125. So the one time axis does not hold, and no line I could write fixes it. The smallest change: loops accepts a tempo input the way transport does, or the transport's beat drives the sequencer's clock.
2. **A starting tempo.** The transport has no option for the tempo it starts at (its `bar({ beats, at })`), and the page's Control has no default from my file. The tempo control's default is therefore whatever the transport package gives (I did not find it in the README). To match the marks' 4 beats a second I would need 240 bpm, and I could not say that in the file.
3. **Confirming the playhead lines up.** I could not see the picture (no browser here, and the custom element is not run by `wb`). The stack, the edge, and the placement of the playhead over the marks are unverified by eye.
4. **Confirming the bar's extent.** `wb show` does not print frame extents, so the `"stretch"` edge's scale is unconfirmed (see guess 6).
5. **A new instrument.** A mark for an instrument not yet held needs a `.plays` and a `.part` line; `.wireEach` picks up its sends but not its Program. A mark for an existing instrument's input needs no line.

## Who is in control

- **The sequencer's clock** (4 steps a second, beat per step) sets how the marks play, and not the page's tempo. Nothing in the file states this.
- **The transport's clock** (16 steps a second) sets the playhead; its beat advances at the tempo, so the two clocks run at different rates (see above).
- **The drums' one-step-late**: the kit sets the delay of `delay: true`; the file does not say how long a step is in seconds.
- **The page edits the file.** Dragging a mark writes back its `at` literal (`arg.sequencer.mark#0:3.at`); the share of each column is edited in place by the page (`show:0.items[0].share`). My literals are a starting point, not fixed text. (The mark values' own literals are not Grip values; I did not test whether the page can edit them.)
- **The tempo range** (40 to 240) is the transport's declaration. I cannot change it from this file.
- **The Event queue sizes** for the reliable wires are sized by the kit from the producers' maxes (the queue bound); I did not set them.
- **The marks** can be dragged on the marks view, and the playhead can be dragged on its grip. Both are the views' own declarations (the marks are Grips, the playhead is a marked Grip). Which takes a click on the empty stack is the kit's default (`hits: "marked"`), not written in my file.
- **The tabs** in the narrow column: the page shows one generated view at a time and chooses which by its tab. My file only sets the starting order.
