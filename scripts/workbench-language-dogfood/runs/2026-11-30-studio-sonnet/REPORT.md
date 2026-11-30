# Report

## Difficulty

3: the wiring and layout came straight from the pages, but making the playhead span every row needed a per-axis scale that the draft's signature does not show and a row count I had to keep by hand.

## What I wrote and why

- `.part(lead) .part(bass) .part(kit) .part(seq) .part(head)`: every Program opened must be handed over. The instruments go to both `.plays` (so marks can name them) and `.part` (so they run), because holding is not running.
- `.wireEach(seq.out.sends)`: one line that covers every member no other line covers, so a mark for another input arrives without a new line. Separate `.wire` calls per member would not do that.
- `.wire(seq.out.sends.kit.hit, kit.in.hit, { delay: true })`: the one-step-late exception. `.wireEach` skips a member a `.wire` starts from. I did not put `delay` on `.wireEach`, which would delay everything.
- `.leave(seq.out.sends.bass.note)`: says "nowhere, on purpose". Just not wiring it would not work, since `.wireEach` would wire it.
- `.wire(page.out.tempo, head.in.tempo)`: plays the transport's own Control. `page.out["head.tempo"]` is for feeding another part, which I don't need.
- `.edge(head.frame.bar, seq.frame.roll, { scale: [1, ROWS], offset: [0, 0] })`: x is beats in both frames, so scale 1 and offset 0 put beat 0 on beat 0. y goes from 0..1 to 0..rows. `"fit"` uses one scale and centers, so it would not span the rows. The anchor form shown has `scale: 1`, so it would not either.
- `.clock("display")`: the default, written so it is visible.
- `.show({ dir: "row", ... })`: written as a literal so the page can edit the shares (3 and 1).
  - `stack: [seq.view.marks, ...]`: the marks are first, so they are at the bottom and give the box its extent.
  - `{ view: head.view.playhead, hits: "marked" }`: only the line (a Grip) takes the pointer, so marks beneath can still be dragged. It is the default unless the package says otherwise, and `refs/transport.md` does not say, so I stated it.
  - `tabs: ["controls", "readouts"]`: the page's own generated views, one at a time.
- `const BEATS`: used by both `.ring` and `.bar`, so the two lengths cannot drift apart.
- `const ROWS = 7`: the mark count, counted by hand (see below).

## Where the pages made me guess

- `loops("<name>")….mark("<ring>", <an Event input of an instrument it plays>, { <the values to send> })`, with "a person drags a mark along its row". Nothing says how a mark's beat position is written or where a drag writes it. I passed only the input's fields and invented no `beat` key. I don't know where my seven marks will sit.
- `.edge(…, { scale: <n>, offset: [<x>, <y>] })`: this shows one number. I used `[1, ROWS]` on the strength of `docs/kit/seam/README.md`, "`{ scale, offset }` as written (a number for every axis, or one per axis)". That row describes an internal function (`normalizeEdge`), not the workbench call. `check.sh` accepting the file does not confirm it.
- Edge direction: "`.frame(<a>, <b>, { scale, offset })` maps a point `p` in `a` to `p × scale + offset` in `b`". I assumed `.edge` reads the same way.
- `delay: true`: no page I read says what it delays by. They list it, and speak of "a loop with no delayed wire". I assumed it means exactly one step, and did not settle whose step (both parts tick "several times a second", at rates not given).
- "its `frame` `roll` … y from 0 to the number of marks": I took this to mean one row per `.mark` call, even where two marks name the same input.
- "a generated view … `readouts`": nothing says what it contains in a workbench. None of the four references lists a readout, so it may be empty. I don't know whether `beat` or the `audio` outputs appear there.
- "`page.out.<control>` into a part that declares `<control>` plays that part's Control": I assumed the generated `controls` view then shows it.
- Pitch and velocity units are not given. I used MIDI-like note numbers.

## What I wrote as text

- `"controls"`, `"readouts"`: generated views, which the draft writes as text.
- `"main"`: the ring's name, as `.mark` takes it as text.
- `"row"`, `"marked"`, `"display"`: option values.
- Part and workbench names, and the `drums` pad and hit names.

Everything a handle could name is a handle.

## What I wanted to write and could not

- **A y scale that follows the number of marks.** I wanted "stretch `bar`'s height over `roll`'s height", for example a per-axis `"fit"` or `"stretch"`. The file cannot read an extent or count the marks. Building the marks from an array would give `array.length`, but the page could then no longer edit them (H011), which would risk the drag. So `ROWS` must be changed by hand when a mark is added. The new mark still arrives without that, but the playhead no longer spans every row and nothing warns.
- **Tempo that reaches the sequencer.** `loops` has no tempo or beat input and no Control. The person's tempo moves only the transport, and the marks play at whatever rate `loops` has. The playhead and the sound may disagree, and `transport.out.beat` has nowhere to go. This is the largest gap in the studio as a whole.
- **Sound.** `tone` and `drums` offer `audio`, and nothing in the draft says it is heard or how to send it to a speaker.

## Who is in control

- **The sequencer's timing:** `loops` decides when each mark plays. No line of mine states its tempo, and the tempo Control does not reach it.
- **Where marks sit:** the package decides their positions on the row (see the first guess).
- **Future wiring:** `.wireEach` wires any new input a mark names. That is intended, but no line names the new wire.
- **Naming the exceptions:** `.leave(...)` and the delayed `.wire` refer to members that exist only while some mark names them. Removing the last bass mark or the last drum mark should make that line fail with B003, so removing a mark can mean editing a second line.
- **A second drum machine or third synth:** each still needs its `.plays` and `.part` lines, but no wire line.
- **Defaults:** `velocity` is 1 where a mark omits it, and `bend` is 0. Wire delivery is reliable with at most 8 records per step. All come from the packages.
- **Page details:** which tab shows first, the contents and labels of `controls` and `readouts`, the tempo's range (40 to 240) and its starting value belong to the page or the package. One line here cannot change the range. I found no way to set the starting tempo.
- **`ROWS`:** it is a `const`, so editing it from the page is not expected to work.
- **Pointer behaviour:** which elements are draggable is up to each package's view. This file only sets `hits`.
