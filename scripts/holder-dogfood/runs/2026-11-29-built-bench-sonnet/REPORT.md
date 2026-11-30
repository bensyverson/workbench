## Difficulty

2: the three files are a few `.wire` lines each, and the only thing that took work was establishing what "one step late" gets you with `delay: true`.

## What the languages send and take

I wrote and changed no package, so this is what the given ones declare.

| Language | Thing | Declared as |
|---|---|---|
| loops | sends: output family `sends` | `out: { sends: { to: "instrument", note } }`: one Event output per distinct input its marks name, `<song>.out.sends.<part>.<input>`, with that input's seam |
| tone | takes `note` | `in`, `Event<{ pitch: f64, velocity: f64 = 1 }>` |
| tone | takes `bend` | `in`, `f64`, `default: 0` |
| tone | sends `audio` | `out`, `f64`, `from: "audio"` |
| drums | takes `hit` | `in`, `Event<{ drum: 'kick' \| 'snare' \| 'hat' }>` |
| drums | sends `audio` | `out`, `f64`, `from: "audio"` |

What I tried first, and where I settled: there was no declaration to choose. In the composing files, my choice was between `.wireEach(song.out.sends)` and one `.wire` per member. I settled on one `.wire` per member (see Deliveries). The first version of each file ran as written.

No file uses either `audio` output or `bend`. The task asks for what the marks send, and no part takes audio. "Hear them together" therefore rests on whatever the host does with `audio`; nothing in these files mixes it.

## Deliveries

Each delivery is one line, `.wire(<what the song marked>, <who gets it>)`. The left side says whom the mark named and the right side says who receives it, so a redirect is visible on its line and editing one line changes one delivery.

**play1.js**
- `.wire(song.out.sends.lead.note, lead.in.note)`: lead gets its notes.
- `.wire(song.out.sends.kit.hit, kit.in.hit)`: the drums get their hits.

**play2.js**
- `.wire(song.out.sends.lead.note, lead.in.note)`
- `.wire(song.out.sends.bass.note, bass.in.note)`
- `.wire(song.out.sends.kit.hit, kit.in.hit, { delay: true })`: the late one, with a comment.

**play3.js**
- `.wire(song.out.sends.lead.note, stand.in.note)`: marked for the first synth, delivered to the third.
- `.leave(song.out.sends.bass.note)`: the second synth's notes, undelivered on purpose.
- `.wire(song.out.sends.kit.hit, kit.in.hit)`

**Why not `.wireEach`.** `.wireEach(song.out.sends)` is shorter, and for play2 `.wire(<kit member>, kit.in.hit, { delay: true }).wireEach(song.out.sends)` reads almost like the task. But the other deliveries are then on no line: a reader has to work them out from the marks, and a new mark is delivered without anyone writing it. With explicit lines, a new mark with no line gets S126, which names it. The cost is that the usual case repeats a name (`sends.lead.note, lead.in.note`), and that S126 is only a warning. For larger files `.wireEach` would be the reasonable choice.

`.plays(x)` delivers nothing and `.part(x)` delivers nothing; each instrument needs both, plus its `.wire`.

## Facts about another Program

The composing files are the only code I wrote.

| Fact | Where read | Could I |
|---|---|---|
| Names of the instruments' inputs and their record fields | `tone/README.md`, `drums/README.md` | yes |
| That the loops' outputs are `sends`, one per input its marks name | `loops/README.md` | yes |
| The handle spelling `song.out.sends.<part>.<input>` | `docs/kit/compose/README.md`, "Port families" (the loops README does not give it) | yes |
| That `<part>` there is the instrument's opening name (`tone("lead")`), not the JavaScript `const` | API.md and compose README | yes; I kept the two names equal so it cannot matter |
| Step lengths: loops 1/4 s, tone and drums 1/8 s | `loops/README.md`, `tone/README.md`, `drums/README.md`, and the runtimes | yes; needed to say what the delay amounts to |
| The loops' limit of 8 records a step per output, and the instruments' 8 a step | READMEs | yes; the kit checks it (S116 per the pages; I did not trigger it) |

## Where the pages made me guess

- Task: "the `drums` receives its hits one step late". Page: "`delay: true` makes the consumer read the previous instant's snapshot" (compose README), and in run/README "A delayed wire reads the snapshot as the instant began, and takes only Events stamped before it." I guessed "step" means the drums' own step. I checked with a temporary copy of `drums` that stopped on its first hit: it stopped at T=0 undelayed and at T=1/8 with `delay: true`. So it is late by one drums step (1/8 s), which is **half a beat of the sequencer**. If the task meant one sequencer step (1/4 s), these files do not do it, and I found no wire option that would.
- The compose page describes `delay` mainly as what "breaks a cycle", and speaks of snapshots. That it is also the way to make an Event arrive late, and how late, is not said in one place.
- The compose snippet ends with `.show(<part>)`. I guessed it is optional, since screens were out of scope. All three files build and play without it.
- The same snippet and `.clock`: I left `.clock` out and relied on the stated default, `"display"`.
- The S202 message for a note wired into the drums says "wire an output whose seam is ..., or an input that takes ...; a wire may rename record fields". It is correct, but for a `sends` member it does not name the input the member was marked for, which is usually what to write.
- The S103 message for an undefined part name ("fix: export default ($) => compose("name").part(…)…") does not say what to write.
- Pages link to drafts and source files I was not given. I did not need them.

## What I wanted to write and could not

- A delay in a stated amount, or in the sender's steps ("one beat late"). `delay` is only on or off.
- Nothing else for these three files.

## Who is in control

Happens with no line in the files saying so:
- **Timing and tempo.** The loops plays four beats a second and each mark fires on the first beat of its ring, starting at T=0. The step lengths are in the packages' runtimes and no line of a composing file changes them.
- **Order within an instant.** Producers step before consumers on undelayed wires, with ties by `.part` order.
- **The delay's length** follows the drums' clock. The line can only turn it on or off.
- **Filled defaults.** A mark with no `velocity` arrives with `velocity: 1`. For a `sends` member the pages say the fill comes from the input the mark named, so in play3 `stand` gets what was filled for `lead` (the same value here, as both are `tone`).
- **Unfed inputs.** Every `tone.bend` stays at its default, 0.
- **Clock.** With no `.clock` call the run is `"display"`.
- **Unused outputs.** `audio` goes nowhere and nothing reports it.
- **Left marks.** In play3 the bass mark still fires; `.leave` discards what it sends.

Editable by one line: each destination, each leave, and the delay.

## Mistakes refused

All tried in throwaway files with `wb run`, then deleted.

**From something a part does not send** (a `sends` member no mark names):
```
B003 .wire: song.out.sends has no member 'lead.bend'. It has: lead.note, kit.hit
  fix: name one of: song.out.sends.lead.note, song.out.sends.kit.hit
```
and a plain output:
```
S111 .wire: part 'lead' (tone 0.1.0) has no output 'signal'. Its outputs: audio
  fix: use one of: lead.out.audio
```

**To something a part does not take:**
```
S111 .wire: part 'lead' (tone 0.1.0) has no input 'notes'. Did you mean 'note'? Its inputs: note, bend
  fix: use one of: lead.in.note, lead.in.bend
```

**Ends that do not fit:**
```
S202 song.out.sends.lead.note cannot feed kit.in.hit: the record has no field 'drum', which the input takes (drum: 'kick' | 'snare' | 'hat') and gives no default for
  fix: wire an output whose seam is Event<{ drum: 'kick' | 'snare' | 'hat' }>, or an input that takes Event<{ pitch: f64, velocity: f64 = 1 }>; a wire may rename record fields ({ rename: { from: "to" } }) but does not transform values
S201 song.out.sends.lead.note cannot feed lead.in.bend: the value is an Event (Event<{ pitch: f64, velocity: f64 = 1 }>) and the input takes an f64 (f64)
  fix: wire an output whose seam is f64, or an input that takes Event<{ pitch: f64, velocity: f64 = 1 }>; a wire may rename record fields (...) but does not transform values
```
Delivering one synth's notes to another synth is accepted, as it should be: the ends fit.

**To a part the file does not hold:**
- Declared but never `.part`ed: `S102 .wire: stand.in.note is a handle of a part not in the composition` / `fix: add it first: .part(stand)`.
- An instrument the song plays but the file does not `.part`: `B003 .wire: song.out.sends.lead.note names lead.in.note, and 'lead' is not a part of this composition: every Program a member names is a part` / `fix: add the Program 'song' holds: .part(lead)`, plus the S102 above.
- A name never declared: `S103 bad_undeclared.js's default export threw: other is not defined` / `fix: export default ($) => compose("name").part(…)…`. Refused, but the fix does not help.

**One input fed by two deliveries:**
```
S112 lead.in.note is already wired (line 15); an input takes one wire
  fix: remove one of the two wires
```
The same came from two value wires into `bend`, and from a redirect into an input that `.wireEach` also fills. The reverse, one member wired to two inputs, is accepted.

**Something sent that no line delivers** (a warning; the run goes on, exit 0):
```
warning: S126 song.out.sends.kit.hit is sent by 'song' and neither delivered nor left: no .wire starts from it, no .wireEach covers it and no .leave names it, so nothing is delivered from it
  fix: write .wire(song.out.sends.kit.hit, kit.in.hit), or .wireEach(song.out.sends) for every member, or .leave(song.out.sends.kit.hit)
```
Wired and also left is refused: `S124 .leave names song.out.sends.lead.note, and a .wire starts from it` / `fix: remove the .leave, or the .wire`.
