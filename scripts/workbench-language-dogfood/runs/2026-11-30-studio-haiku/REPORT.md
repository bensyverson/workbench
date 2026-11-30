# Report: the studio workbench

## Difficulty

3 of 5. Most of the file follows directly from the pages (parts, wires, `leave`, `wireEach`, the page tree). Four things I could not settle from the pages and had to guess: where a mark's start beat comes from, the direction of the `.edge` between the two frames, the spelling of a family member's handle in `.leave`, and whether a delayed reliable wire needs an `overflow` option. Those are listed below.

## What I wrote and why

File: `workbench.js`.

- `import { workbench, page } from "kit/workbench";` and one import per package by its name (`loops`, `tone`, `drums`, `transport`). Required by R3 and the draft.
- `const bass = tone("bass").wave("saw");`, `const lead = tone("lead").wave("sine");`. Two tones, as asked. Wave names are the package's own spellings. Part names are the opening names, identifiers, and differ from the imported builder names so no `const` shadows an import.
- `const kit = drums("kit").pad("kick", …).pad("snare", …).pad("hat", …);`. I declared all three pads so every drum name a mark may send is one the Program declares. The decay values are my choice.
- `const seq = loops("seq").plays(bass).plays(lead).plays(kit).ring("main", { beats: 16 })`. `.plays` takes the held Programs by handle, since `loops` takes a Program, not a name. `beats: 16` is my choice (four bars); it must equal the transport's beats.
- `.mark("main", bass.in.note, { pitch: 36 })`, `.mark("main", lead.in.note, { pitch: 60 })`, `.mark("main", kit.in.hit, { drum: "kick" })`. One mark per instrument, so there are three rows. The input is named by the instrument's handle, as R4 requires. The record values are the package's record fields; `velocity` takes its default of 1. Pitch as a MIDI-like number is my guess.
- `const beat = transport("beat").bar({ beats: 16 });`. Same beat count as the ring.
- `.part(bass).part(lead).part(kit).part(seq).part(beat)`. I handed every opened Program to `.part`, including the two tones and the drum machine that `seq` holds. My reading: `loops` "runs none of" its instruments (refs/loops.md), and holding does not run a Program (API.md, `program()`), so without `.part` the instruments would not step. The draft's wording "(or to a Program that holds it)" could also mean holding alone is enough; I took the reading that makes them run.
- `.wire(page.out.tempo, beat.in.tempo)`. The person's tempo Control (min 40, max 240, from `transport`'s UI) plays the transport's `tempo` input. This is what the draft calls a Control wire.
- `.wire(seq.out.sends.kit.hit, kit.in.hit, { delay: true })`. The one-step-late rule for the drums. Explicit, so `wireEach` skips it.
- `.leave(seq.out.sends.lead.note)`. The second tone's marks go nowhere, on purpose. I wrote the family member as `<holder>.out.<family>.<part>.<input>`, the form in draft-api.md's `.leave` line, with no `.in.` segment. API.md's family form uses the same shape.
- `.wireEach(seq.out.sends)`. Every other member of the `sends` family, meaning `bass`'s `note`, goes to its named input with no options. Future members of the family are wired by this one line; see "Who is in control" for the limit.
- `.edge(beat.frame.bar, seq.frame.roll, "fit")`. Both frames declare extents, so `"fit"` is available. This maps the playhead's frame onto the marks' frame: beat 0 onto beat 0 and the bar's full height onto all rows. The direction (from the playhead's frame to the bottom view's) is my guess; see below.
- `.show({ dir: "row", items: [ … ] })`. Two columns. The wide cell (share 3) is `{ stack: [seq.view.marks, beat.view.playhead] }`, marks at the bottom since the stack's first item is the bottom. The narrow cell (share 1) is `{ tabs: ["controls", "readouts"] }`. The shares, and the choice of `"row"` for side-by-side, are my guesses.
- `.clock` is left out, so it is `"display"`.
- The default export keeps the draft's `($) =>` form. The workbench reads no `$`; I kept the parameter because the draft's template has it.

## Where the pages made me guess

1. **Edge direction.** draft-api.md: "Every other view is placed by the frame path from its frame to the bottom one's, so relate the two frames with `.edge`." It does not say which argument of `.edge` is the "from" side. I wrote `.edge(beat.frame.bar, seq.frame.roll, "fit")` on the reading that the first frame is the one that sits in the second, matching `.frame(a, b)` in API.md (a point in `a` goes to `b`). The compose README that would settle it is not in the folder.
2. **`"fit"` and the playhead's height.** `"fit"` uses both extents, so the bar's 0 to 1 spans the roll's 0 to 3 rows. I took that as "spanning every row", the task's words. The pages do not say `"fit"` takes y as well as x.
3. **A mark's start beat.** refs/loops.md says a person "drags a mark along its row", and `.mark(<ring>, <input>, { values })` takes "the values to send". Neither says where a mark starts on the beat axis, or where its beat is stored. I wrote no beat. This is a gap; see below.
4. **Family member handle in `.leave`.** draft-api.md writes `.leave(<part1>.out.<family>.<part2>.<input>)`; I read `<input>` as the input's bare name (`note`), so the full handle is `seq.out.sends.lead.note`. The Program-handle form for `to` members in API.md ("Wiring and running a port family's members") agrees with that.
5. **`overflow` on the delayed drum wire.** The draft lists `overflow` among the wire options and says S116 refuses a reliable wire that can overflow. I could not tell from the pages whether a one-step delay makes that wire able to overflow, and I did not set `overflow`: `keepLast` or `keepFirst` would drop hits silently. If the kit refuses this wire as S116, the fix is one option, and I could not choose which without knowing the drum machine's needs.
6. **Shares and `dir`.** `{ dir: "row", items: [...] }` is my reading of "two columns". The `share` values 3 and 1 are my choice for "wide" and "narrow". The draft says `share` is a relative size.
7. **Values for the packages.** Wave names `"saw"` and `"sine"`, pad decays (0.4, 0.2, 0.05 seconds), pitches 36 and 60, `beats: 16`, and the drum name `"kick"` are my choices. The packages' pages give the types and ranges but no defaults or musical meaning, except that a Control's range is 40 to 240.
8. **Generated view names.** `"controls"` and `"readouts"` are the names in the draft's table of generated views. I used them as the page writes them.
9. **Hit targets.** I relied on the default `hits` of a view, `"marked"`, for the playhead on top of the marks. The task requires that a person can still drag a mark and the playhead; the playhead's line is a Grip, and each mark is a Grip, so both are marked. I did not write `hits` explicitly.

## What I wrote as text

- `"studio"`, `"beat"`, `"seq"`, `"bass"`, `"lead"`, `"kit"`: the Program names and workbench name. Required: they are the openers' names, not handles.
- `"main"` (the ring name): a text argument of `.ring` and `.mark`. The loops reference gives no handle for a ring, so text is the only way in.
- `"saw"`, `"sine"`, `"kick"`, `"snare"`, `"hat"`, `"kick"` as a drum value: the packages' own enum arguments, written as text because the grammar takes text for them.
- `"fit"` in `.edge`, and `"row"` in `dir`: the draft's own spellings.
- `"controls"`, `"readouts"`: generated view names, as the draft writes them.
- `"display"` is not written; left out is the default.

## What I wanted to write and could not

1. **A mark's start beat.** I wanted to say where each mark sits on the beat axis. The loops reference gives no argument, field or handle for it. I wrote none, so every mark's place is undefined in this file.
2. **A link from the tempo or the playhead to the sequencer's playback.** I wanted the tempo to set how fast the sequencer plays, and the playhead to follow the sequencer's position. `loops` has no inputs (its reference lists only outputs), and nothing it offers is a beat or a tempo. So the tempo changes only the transport's own state, and the transport's `beat` output is wired nowhere except to the playhead view.
3. **A check that the two beat counts match.** The file says `beats: 16` twice. Nothing ties them, and the pages do not say what happens when they differ. See "Who is in control".
4. **A value from the sequencer into `tone.bend`.** `tone.bend` is a value input, and marks send only Events, so I had no way to drive pitch bend from the sequencer. I did not try.

## Who is in control

- **The sequencer's clock.** `loops`, `tone`, `drums` and `transport` each "step on its own, several times a second". The file does not state the ordering of their steps, and the sequencer does not wait for the transport.
- **The beat counts.** `"fit"` maps each frame's extent onto the other's. If one part's beats change (the ring's, or the transport's), or a second ring longer than 16 beats is added (so `roll`'s extent changes), `"fit"` rescales the playhead to the new extent with no error. Nothing refuses the mismatch and the page does not say so. Editing one number changes where the playhead is drawn.
- **Future marks.** `.wireEach(seq.out.sends)` wires every family member that is not covered. But the members that exist now are `bass`'s `note`, `lead`'s `note` (left) and `kit`'s `hit` (delayed). A new mark for an input of an instrument already in `.plays` gets a member and is wired by `wireEach` with no line of its own. A mark for a new instrument needs `.plays` and `.part` lines, since a held instrument is not wired and not run until it is handed to `.part`. A new Event input on an existing tone or drum machine does not exist in these references.
- **Drags.** The marks drag only in the view; the file states no effect of a drag. The playhead's drag moves the transport's beat, which nothing reads except the playhead itself. The tempo Control's range (40 to 240) is the transport's declaration, not this file's.
- **Hit routing.** Which view a click reaches on the stack depends on the view's default `hits`, `"marked"`. A future marked element in the playhead would take hits from the marks beneath it.
- **Delay.** The drum machine hears its hits one step late. The step is the kit's own, not a time in seconds, so its length depends on how often the drum's clock steps.
- **The silent tone.** The second tone's marks are silent by the `.leave` line alone. Anyone who removes that line gets a wire from the marks to `lead`, with no other change.

## Checks

`./check.sh` reports one violation: `REPORT.md:1: report: there is no REPORT.md`, which this report fixes. `workbench.js` passed every check it runs. A clean check does not prove the file right; I checked the file against the pages by reading. Nothing was run (R6).

## Pages I could not read

- `docs/kit/compose/README.md` is linked from START.md, API.md and draft-api.md, but is not in the folder. It would settle the `.edge` direction, `"fit"`, the family member handle, and the `overflow` question. I did not look for it elsewhere.
- `docs/kit/run/README.md`, `docs/kit/page/host/README.md`, `docs/kit/view/README.md` (present, but I read only its link list), `docs/kit/package/README.md`, `docs/kit/define/codes.js` and `project/2026-11-29-view-contract-draft.md` are linked from the pages and are not in the folder.
- `docs/kit/define/README.md` and `docs/kit/seam/README.md` I read only in the lines the search returned, not in full.
