## Difficulty

2: every wiring and layout need had a documented call and the file played with no errors on the first run, but the pages leave you to notice for yourself that the playhead and the sequencer do not share a tempo.

## What I wrote and why

- `.plays(lead)`, `.plays(bass)`, `.plays(kit)`: lets `seq` name those instruments' inputs in marks. It wires and runs nothing, so each instrument is also a `.part`.
- `.mark("main", <instrument>.in.<input>, …)`: named by handle. This creates the `seq.out.sends.…` member; it sends nothing by itself.
- `.part(seq).part(lead).part(bass).part(kit).part(head)`: makes each Program run and lets wires and views name it.
- `.wireEach(seq.out.sends)`: every remaining marked input receives, so a mark for a new input needs no new line. I preferred this to one `.wire` per instrument.
- `.wire(seq.out.sends.kit.hit, kit.in.hit, { delay: true })`: the first exception. `delay` is the only documented way to be a step late. A hit sent at T=0 is in `kit.hits` at T=1/8, and one sent at T=1/2 at T=5/8.
- `.leave(seq.out.sends.bass.note)`: the second exception. `bass` is the second `tone`. It states the intent, whereas omitting the wire would warn (S126). After play, `bass.notes` is 0 although `seq` pushed to it.
- `.wire(page.out.tempo, head.in.tempo)`: gives the person the `transport` package's own tempo Control. No run sent it an input.
- `.edge(head.frame.bar, seq.frame.roll, "stretch")`: beat 0 lands on beat 0 and the bar's height covers every mark row, including rows added later. A numeric `scale` would need the row count typed in and kept up to date. `"fit"` would keep one scale for both axes and not span the rows.
- `const BEATS = 8`, used by both `.ring` and `.bar`: `"stretch"` is a true shared time axis only while the two lengths are equal. With two literals, changing one would silently rescale the playhead. This keeps them equal in one line.
- `{ stack: [seq.view.marks, { view: head.view.playhead, hits: "marked" }] }`: marks at the bottom, so their frame is the box, and the playhead drawn over them. `hits: "marked"` is the documented default, but I wrote it because a package may set its own and neither the README nor `wb show` says whether `transport` does. With it, only the line takes the pointer, so marks beneath stay draggable.
- `{ dir: "row", items: [{ share: 3, … }, { share: 1, … }] }`: the two columns. The 3:1 ratio is my choice for "wide" and "narrow".
- `{ tabs: ["controls", "readouts"] }`: the page's generated controls and readouts, one at a time.

## Where the pages made me guess

- workbench/README.md: "`delay: true` | the consumer reads the previous instant's snapshot … On an Event wire the consumer takes only records stamped before its instant". I guessed this is what "one step late" means. The play showed one `drums` step (1/8 s).
- API.md: "`.show` takes what the page shows", and the task's "the page's controls and its readouts". I took these to be the generated views `"controls"` and `"readouts"`. The pages list the names but do not say what `readouts` holds when no part declares `tiles`. I could not find out whether these four packages declare any, so that tab may be empty. No browser was used.
- workbench/README.md: "a playhead over a piano roll (the playhead's Grip is marked; a click anywhere else reaches the roll)". I assumed the given packages behave this way. `wb show` does not list a view's `hits`, frame extents or the edge, even with `--json`, so I could not confirm the placement or the pointer behaviour.
- The task's "the second `tone`": I took it as the second one passed to `.plays` (and `.part`), `bass`.
- The task's "A person who later adds a mark for another input": today each instrument has only one Event input. A mark on `bend` is refused (B003: "'bend' is a value input of bass; this takes an Event input: 'note'"). So I read this as any input a mark can name.

No tool message misled me. check.sh's `G004 … there is no REPORT.md` was expected.

## What I wrote as text

- `"main"`, the ring's name in `.mark`: this is how `loops` takes it, and there is no handle for it.
- `"controls"` and `"readouts"`: the pages give generated views as strings.
- `"stretch"`, `"marked"`, `"row"`: documented words.

Every port, frame and view is named by handle.

## What I wanted to write and could not

- **One tempo for both.** `loops` has no input or param for tempo. It steps four times a second and plays by beats of that clock (240 beats a minute), while `transport` starts at 120. At T=2, `seq.beat` was 9 (steps counted) and `head.beat` 4.125. The playhead therefore moves at half the speed of what is sounding, and does not show which mark is playing. The Control changes only the playhead. Setting it to its maximum, 240, would match the rate, but nothing keeps the two in phase, especially after a person drags the line. I could also not set a starting tempo, as `transport` has no argument or param for it. The page meets "drawn over, on one time axis" geometrically, not musically.
- **Following the playhead.** `head.out.beat` has nowhere to go in `loops`.
- **Exceptions that survive editing.** `.leave(seq.out.sends.bass.note)` fails to build (B003) once the last mark on `bass` is removed; I tried this. By the same rule the delayed `kit.hit` wire should fail if the last drum mark goes (not tried). So removing a mark can require editing a second line. I found no way to say "everything to this part, if any".
- **Sound.** The `audio` outputs of both tones and the drums go nowhere; the pages describe no audio output.

## Who is in control

Things that happen with no line in my file stating them:

- The clocks: `loops` steps 4 times a second, `tone` and `drums` 8, `transport` 16. The workbench's `"display"` clock is the default.
- The sequencer's speed (hence the 240 above) cannot be changed by editing any line. `BEATS` changes the loop's length, not its speed.
- The starting tempo of 120, the Control's range of 40 to 240 and its label all come from `transport`.
- `velocity` is filled with 1 where a mark gives none.
- The size of "one step late" is the `drums` clock's, not mine.
- A new mark is delivered automatically by `.wireEach`, which is intended. A new mark on `kit.in.hit` is delayed, and one on `bass.in.note` is dropped.
- A new instrument still needs its own `.plays` and `.part` lines.
- Dragging a mark or the playhead writes the new `at` back into this file's literals.
- The order of mark rows follows the order of the `.mark` calls, and the row height changes with their number.

What was checked: `./check.sh` and `wb run` with no inputs showed no errors, the deliveries above, and `bass` receiving nothing. The final `./check.sh`, with this report in place, passed. Not checked: anything in a browser, including the layout, the overlay, dragging and the tempo Control.
