# Report

## 1. Difficulty

3: the Grammar and files were short to write, but neither the pages nor the draft say how a language of mine makes Programs run together, so the central behaviour rests on a guess.

## 2. What my language sends and takes

**Nothing.** The screen's Dialect is `defineDialect({ name: "screen" })`: no ports (fixed or following the Program), no state, no lambdas, no runtime.

What it handles are other Programs' ports, named by **handles**, not text:

| Slot | Takes | Meaning |
|---|---|---|
| `.part(p)` | `program("part")` | the screen holds `p` |
| `.wireEach(p.out.<family>, { delay? })` | `handle("out", { of: "part", family: true })` | deliver each member to the input it names, unless a `.wire` or `.leave` mentions it |
| `.wire(a.out.<…>, b.in.<…>, { delay? })` | two handles | one delivery |
| `.leave(p.out.<family>.<member>)` | one handle | deliver this one nowhere, on purpose |

What I tried first: a screen that is itself a relay, with a `to` family of its own and a runtime that forwards records. I dropped it because the draft says a member reaches an input only when "a workbench Program wires the member", and this screen is that Program.

Changes to the draft's calls:

- **Added `.leave`.** The draft says "To send nothing from a member, write every other wire and no `.wireEach`." That costs the short form exactly when one thing is dropped, and the omission looks the same as forgetting. The draft's own warning ("no wire and no `.wireEach` carries anywhere") would still fire. The task asks for both in few words and on purpose.
- **`.wireEach` skips left members** as well as wired ones.
- **Options are only `delay`.** I left out `rename`, `set` and `overflow`: the task needs none, and my fit check would have to redo what each of them means.
- **An undelivered member is an error, not a warning.** A check has only `ctx.error`.
- **A redirected or left member may name a Program the screen does not hold.** The draft says every Program a member names must be a part. I require it only where `.wireEach` would deliver there (R003).

I kept the names `part`, `wire` and `wireEach`, which the existing glue pages and the draft already use.

## 3. Deliveries

**examples/1.js**
- `.wireEach(song.out.sends)`: delivers `lead.note` to `lead` and `kit.hit` to `kit`. Everything goes where the marks say, so one line is enough, and it still holds when a mark is added for another held instrument.

**examples/2.js**
- `.wireEach(song.out.sends)`: delivers `lead.note` and `bass.note` as marked.
- `.wire(song.out.sends.kit.hit, kit.in.hit, { delay: true })`: the one exception. It repeats the destination, which I accept: the line reads as a whole delivery without knowing a second option form. `.wireEach` leaves this member alone, so the drums are not fed twice. I did not write three `.wire`s, which would stop following the marks.

**examples/3.js**
- `.wireEach(song.out.sends)`: delivers only `kit.hit`, since the other two members are mentioned below.
- `.wire(song.out.sends.lead.note, spare.in.note)`: the redirect.
- `.leave(song.out.sends.bass.note)`: undelivered on purpose, and visible to a reader.

Order of these lines does not matter.

## 4. Facts about another Program

All are read in the root's `check` from `ctx.programs`. There is no runtime, so nothing is read at run time.

| Fact | Where read | Could it? |
|---|---|---|
| a part has the output or input named | the kit, from the handle | yes (B003) |
| an output is a `to` family | `.out.<port>.family` | yes |
| the members a part sends | `.out.<port>.members` | yes |
| the input each member names | `members[m].to` | yes |
| the kind, seam, fields, types and defaults of both ends | `kind`, `seam`, `fields` | yes, with the guesses in section 5 |
| whether the screen holds a member's target | my own `record.part` | **by name only** |
| the target is the same Program value as the part | nowhere | **no.** Two different `tone("lead")` values, one played and one held, would pass |
| the most records an output pushes and an input takes | not in `ctx.programs` | **no**, so I cannot refuse a queue that can overflow |
| whether a value input is `required` | not in the port data the draft gives | **no**, so an unfed required input is not refused |
| frames and their conversions | no `.frame` slot | not attempted; a differing type string is refused |

## 5. Where the draft or the pages made me guess

1. **The main gap.** "Programs run together when a workbench Program holds them all and wires them." and "A language that wires (a workbench language) reads a family's `members` to do what `.wireEach` means." Nothing says how a Grammar declares itself a workbench language: which slot holds parts, which are wires, how `delay` is passed on, or who steps the held Programs. Meanwhile "your runtime is not handed it and nothing steps it". I invented no key. My files build and check on paper, but **I know of nothing that would make them run**. Smallest change: a Grammar-level declaration naming the slot that holds parts and the slot whose two handles (plus options) are a wire, with `leave` and `wireEach` expanding into it.
2. "**To treat one member differently, write its `.wire`.** `.wireEach` then leaves that member alone." These are described as calls a workbench Program has. I read them as semantics I must implement in my own Grammar and check.
3. The "What the kit checks" table ("A wire's two ends that do not fit; an input wired twice … the wire's usual S codes"). I assumed none of these apply to my slots, since the kit cannot know they are wires. If it does, R004 and R005 duplicate it.
4. "The compose" pages the kit pages point to (`compose/README.md`) are not in `docs/`. I did not look elsewhere. The wire fit rules are therefore mine: I refuse a missing field without a default, a differing type string, and an extra sent field. The real compose may allow the last.
5. "`(for a record seam)`" and "A name the Program does not have is refused, never `undefined`. … Do not guard a read with `?.` or `??`." It is unclear whether `.family` on a plain port, `.fields` on a non-record port or `.default` on a field counts as such a read. I test with `Object.hasOwn`.
6. The record form of a **family** handle is not given. I assumed `{ part, side, name }`.
7. The spelling of `fields[f].type` is not given. I compare the strings exactly.
8. "`handle(<side>, { of: "<ns>" })` argument takes a member." I assumed it also takes a plain port.
9. The record of a repeated slot with an `opt` argument: I assumed each call is a list `[a, b]` or `[a, b, opts]`, and that a slot never called may be absent.
10. `at: { slot: "part", name }` on a name declared by `program()`: assumed to work as for `name()`.
11. START.md asks for imports only from `"kit/define"` and my own files in language files; the examples import `tone`, `drums` and `loops` as the task says.
12. API.md's list of what to import from `"kit/define"` does not include `program` and `handle`; the draft says they do.
13. "one step late": whose step is not said for a screen. I pass on `delay: true` and leave its meaning to the wire.
14. The rings, beats, pitches, waves, decays and the ring name in the examples are my own values.
15. A `to` member's `to` is given as `{ part, side, name }`, with no `member`. A mark on one member of an input family would not be told apart; none of the three languages has one.

## 6. What I wanted to write and could not

- A declaration that my slots are the kit's wires, so that fit, fan-in, overflow, cycles and running are the kit's and not copied or missing in my check.
- A warning from a check (`ctx.warn`), for an empty `.wireEach` and perhaps an undelivered member.
- An identity test: is the Program a member names the very one in `.part`?
- An override that says only what differs, such as `.except(member, { delay: true })`. I could have written it, but the full `.wire` is the draft's form and reads on its own.
- A cycle without `delay` cannot be refused: nothing tells a check which outputs depend on which inputs.

## 7. Who is in control

- `.wireEach` delivers things no line lists one by one. Which they are is set by the marks in `loops`: adding a mark adds a delivery.
- An override takes only its own options. If `.wireEach` carried `{ delay: true }`, a `.wire` for one member without it would not be late.
- `velocity` is 1 where a mark leaves it out. The default is `tone`'s, and `loops` fills it.
- No line says where any `audio` goes. If anything is heard, the host or the kit decided it.
- In example 3, `lead` and `bass` are held and receive nothing. `lead`'s silence is a consequence of the redirect line, not a line of its own.
- Whatever steps the parts, its clock, and the size of a "step" are stated nowhere.
- To change one delivery, the author changes or adds one line. Dropping a part takes several: its `.part`, its `const`, its `.plays` and its marks.

## 8. Mistakes refused

| Mistake | What refuses it |
|---|---|
| from something a part does not send | the kit, from the handle: B003 with the members there are (the draft's rules) |
| to something a part does not take | the kit, from the handle: B003 |
| two ends that do not fit | my check R004, reading `kind`, `seam` and `fields` of both ports |
| to a part the screen does not hold, written in a `.wire` | the draft's handle rule: B003 (a Program never handed to anyone is B016) |
| to a part the screen does not hold, through `.wireEach` | my check R003, reading `members[m].to.part` against my `record.part`; by name only |
| one input fed by two deliveries | my check R005, over the written wires and my expansion of `.wireEach` (reads `members` and `.to`) |
| a sent thing no line delivers or leaves | my check R008, reading every held part's `to` families and my `wire`, `wireEach` and `leave` lines. It is an error, since a check cannot warn |

Also mine: R001 (`.wireEach` of an `each` family), R002 (it delivers nothing), R006 (`.leave` of something that is not a `to` member), R007 (left twice, or both wired and left).

Each message ends in a `tip` that says what to write. None of this has been run.
