# REPORT

## 1. Difficulty

**2.** The glue surface is documented in one place (compose/README.md) and the three packages are small, so each file was a few lines; what cost time was finding the member-naming rule and the delay semantics, not writing the code.

## 2. What the languages send and take

Declared by each package's own Dialect; I read them from the packages' READMEs and dialect files (the packages are inputs, not kit source).

- **loops** sends: `sends`, an output family declared `ports.out.sends: { to: "instrument", note: … }`. It has no fixed members. One member appears per distinct instrument input its marks name, carrying that input's seam. It takes nothing. The `mark` call (`handle("in", { of: "instrument", kind: "event" })`) is how it names an instrument's Event input, so the loops cannot send to a value input such as `bend`.
- **tone** takes: `in.note`, `Event<{ pitch: f64, velocity: f64 = 1 }>`, and `in.bend`, `f64` with default 0 (a value input, so no loops mark can reach it). Sends: `out.audio`, `f64`.
- **drums** takes: `in.hit`, `Event<{ drum: 'kick' | 'snare' | 'hat' }>`. Sends: `out.audio`, `f64`.

How it is declared: the seams are in each Dialect's `ports` (`in`/`out`, with `seam`, `note`, `default`/`to`), exactly as seams in API.md describe. I tried nothing else first: the `to` family was the only way to express "one output per instrument input the marks name", since the loops does not know its instruments' names until the file wires them.

Why I settled here: the packages were given, so the seams were not mine to change (R2). Everything the glue needed (which member exists, what each carries) comes from these declarations.

## 3. Deliveries

Each delivery is one `.wire` or `.leave` line. I wrote each one on its own line, with no `.wireEach`, so changing one delivery changes nothing else, and the reader can see every target.

**play1.js**
- `.wire(sequencer.out.sends.lead.note, lead.in.note)`: the loops' notes for the tone. The member is named `<holder>.out.sends.<part>.<input>`, the form compose/README.md gives for a `to` member.
- `.wire(sequencer.out.sends.kit.hit, kit.in.hit)`: the loops' hits for the drums.

**play2.js**
- `.wire(sequencer.out.sends.lead.note, lead.in.note)` and `.wire(sequencer.out.sends.pad.note, pad.in.note)`: the two tones, as in play1.
- `.wire(sequencer.out.sends.kit.hit, kit.in.hit, { delay: true })`: the drums' hits arrive one step late. The option is on this wire only, so the other deliveries are untouched.

**play3.js**
- `.wire(sequencer.out.sends.lead.note, spare.in.note)`: the first tone's marks go to the third tone instead. `spare` is not played by the loops; it is added with `.part` only.
- `.leave(sequencer.out.sends.pad.note)`: the second tone's notes go nowhere, on purpose. The `.leave` also stops the S126 warning that would otherwise say so.
- `.wire(sequencer.out.sends.kit.hit, kit.in.hit)`: the drums, as marked.

Every held Program (`lead`, `pad`, `kit`, and `spare`, which is not held) is also added with `.part`, because compose/README.md says every Program a member names must be a part, else B003. I did not call `.show`: the task says to leave what a screen shows out, and the build passed without it.

I did not add pads to the drums' Programs for their own sake: I added the three from drums/README.md (`kick`, `snare`, `hat`) so the drum machine is a realistic instance.

## 4. Facts about another Program

- **Input names** (`note`, `bend`, `hit`) and **record fields** (`pitch`, `velocity`, `drum`): from each package's README and dialect file. Also confirmed by the kit: a wrong name in a glue (mistake b) answered "has no input 'strike'. Its inputs: hit".
- **The `velocity` default** (`f64 = 1`): from tone's dialect. A mark for the pad omits `velocity` (`{ pitch: 48 }`), and the mark's check accepted it.
- **The `to` member name** `<part>.<input>` (for example `lead.note`): from compose/README.md ("`<part2>.out.<port2>.<part>.<input>`") and loops/README.md. I also read loops' runtime (`loops.runtime.js`) to see how it keys its sends; the glue does not need that key, but it confirms the name the glue uses.
- **Output name** `audio` and its seam `f64`: from each Dialect. Confirmed by mistake (a), which said "has audio".

All of these were read from the package files and the pages, and each check confirmed them. Nothing needed a kit source file.

## 5. Where the pages made me guess

- **`delay: true`**: compose/README.md describes it as "makes the consumer read the previous instant's snapshot, which breaks a cycle". Another passage says "a delayed wire holds one step's records to the next instant". The task says "one step late", and I took `{ delay: true }` on the Event wire to mean that. **I did not verify the timing**: the run report prints no records or counts, so I could not see when a hit arrived.
- **`.show`**: compose/README.md says "One thing, once", with no statement that it is required. I left it out and the build passed; I am guessing it is optional.
- **`wb run` output**: API.md says it prints "what was played", but the output shows only `played 4 s, seed 0, no inputs`, with no record counts. This is a gap, not a guess (see section 6).

## 6. What I wanted to write and could not

- **Observe a delivery.** I wanted to see that a note reached the tone, and that the hit arrived one step late. `wb run --json` returns each part's state (`running`) and the diagnostics, but nothing about records on a wire. So my claim that the deliveries work rests on the build passing and on reading the wires, not on a played record.
- **Send a loops mark to a value input** (`tone.in.bend`). The loops only names Event inputs, so the glue cannot drive `bend` from the loops. The kit gave no other way from a glue, and I did not invent one.
- **Give the delay a length.** `delay` is a boolean. The task's "one step" fit it, but I could not say "one beat" or "two steps".

## 7. Who is in control

- **Timing of the marks** is the loops' own: its runtime plays four beats a second, and a mark plays on the first beat of each turn of its ring. The glue can change the ring's `beats`, not the beat rate, and cannot change when a mark plays within a ring.
- **The clock** is the composition's default (`display`), because my glue makes no `.clock` call. A host with a different clock source would run these files differently. This is not stated in the files.
- **Play3's pad still runs** (it is a part), playing with no input. Its own runtime decides what it does with silence.
- **The loops' sends** are pushed into queues whose maximum (8 a step) the composition checked (no S116).
- **Edited by one line, the author could not change**: the loops' beat rate and ring timing (they live in the loops package); the drums' and tones' steps (their own runtimes); and whether a mark can reach `bend` (the loops' `mark` only takes Event inputs).

## 8. Mistakes refused

I wrote each mistake as a separate file beside the packages, ran `./check.sh <file>.js`, and deleted each file afterwards.

- **a. A delivery from something a part does not send**: `.wire(kit.out.hits, lead.in.bend)`. Refused, S111:
  > `.wire: part 'kit' (drums 0.1.0) has no output 'hits'. Its outputs: audio`
  > `fix: use one of: kit.out.audio`
- **b. A delivery to something a part does not take**: `.wire(sequencer.out.sends.kit.hit, kit.in.strike)`. Refused, S111:
  > `.wire: part 'kit' (drums 0.1.0) has no input 'strike'. Its inputs: hit`
  > `fix: use one of: kit.in.hit`
- **c. A delivery whose two ends do not fit**: `.wire(kit.out.audio, lead.in.note)`, an `f64` into an Event. Refused, S201:
  > `kit.out.audio cannot feed lead.in.note: the value is an f64 (f64) and the input takes an Event (Event<{ pitch: f64, velocity: f64 = 1 }>)`
  > `fix: wire an output whose seam is Event<{ pitch: f64, velocity: f64 = 1 }>, or an input that takes f64; a wire may rename record fields ({ rename: { from: "to" } }) but does not transform values`
  - The same file also got an S126 warning, but only because that file did not wire `sequencer.out.sends.lead.note`. It is not part of this test.
- **d. Something delivered to a part the file does not hold**: `.wire(ghost.out.audio, lead.in.bend)`, with `ghost` made but not added. Refused, S102:
  > `.wire: ghost.out.audio is a handle of a part not in the composition`
  > `fix: add it first: .part(ghost)`
- **e. One thing a part takes fed by two deliveries**: two wires into `lead.in.note`, from `sequencer.out.sends.lead.note` and `sequencer.out.sends.pad.note`. Refused, S112:
  > `lead.in.note is already wired (line 12); an input takes one wire`
  > `fix: remove one of the two wires`
- **f. Something the loops sends that no line delivers, with no leave**: play3 without its `.leave` line. Not refused: a warning, S126. The composition still builds and plays:
  > `sequencer.out.sends.pad.note is sent by 'sequencer' and neither delivered nor left: no .wire starts from it, no .wireEach covers it and no .leave names it, so nothing is delivered from it`
  > `fix: write .wire(sequencer.out.sends.pad.note, pad.in.note), or .wireEach(sequencer.out.sends) for every member, or .leave(sequencer.out.sends.pad.note)`

Every message above was copied from the kit's output (`./check.sh <file>.js`).

Other files: `./check.sh` writes `log.jsonl` in this folder (the check's own log, via `HOLDER_TRIAL_LOG`). I did not touch the packages, so I did not run `hash.sh`.
