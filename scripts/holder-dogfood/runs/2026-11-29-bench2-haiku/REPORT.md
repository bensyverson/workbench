# REPORT: the screen language

## 1. Difficulty

**3 of 5.** Writing the screen was short, but the draft leaves two things I needed unsettled (the way to leave a member undelivered on purpose, and what `.wireEach` does with a member that has no wire), and the pages I was pointed at for the wire checks and the other three languages are not in the folder.

## 2. What my language sends and takes

The screen has **no ports of its own**: its Dialect is `defineDialect({ name: "screen" })`, with no types, operations, state or run. A screen sends and takes nothing; it holds parts and says how their ports connect.

- **Parts (fixed):** `part`, a `program("part")` slot. A part is a Program value of any language. Its name is the Program's opening name, so the screen's record keys each part by that name.
- **Deliveries (fixed):** `wire`, `wireEach`, `leave`. Their ends are `handle("out", { of: "part" })` and `handle("in", { of: "part" })`, so the ports they name follow what each held Program declares. A `to` family's members are the ports that follow the Program: `beat.out.sends.lead.note` exists because loops declares `sends` and the mark names `lead`'s `note`.

What I tried first: `wire` only, one line per member, with no `wireEach`. That was correct but broke "few words" (file 1 would be one line per member, and every line would repeat the loops name). Second: `wireEach` as the draft writes it, with no `leave`. That fails file 3: the draft's `.wireEach` sends every member that no `.wire` starts from, so `pad.note` would be delivered, and the draft's only way to send nothing is to write every other wire and no `wireEach` (draft, "A `to` member ..."). That would break the "few words" rule for the whole family. Settled on `wireEach` + `leave`: `wireEach` skips members that have a `.wire` or a `.leave`, and `leave` is my own construct.

## 3. Deliveries

Each line that delivers something, and why.

**`examples/1.js`**
- `.wireEach(beat.out.sends)`: every member of loops' `to` family goes to the input it names (`lead.note`, `kit.hit`). This is the "few words" form.

**`examples/2.js`**
- `.wireEach(beat.out.sends)`: as in file 1; covers `lead.note` and `pad.note`.
- `.wire(beat.out.sends.kit.hit, kit.in.hit, { delay: true })`: a member with its own `.wire` is skipped by `wireEach`. `delay: true` is the kit's wire option for one step late (API.md, "Seams": wire options).

**`examples/3.js`**
- `.wireEach(beat.out.sends)`: covers `kit.hit`. `lead.note` and `pad.note` are skipped by it, because each has its own line.
- `.wire(beat.out.sends.lead.note, third.in.note)`: the first tone's marks go to the third tone instead.
- `.leave(beat.out.sends.pad.note)`: the second tone's marks go nowhere, on purpose. This is my construct; the draft has no way to say it without the warning (see section 6).

The mistake checks are in `lang.grammar.js` `check(record, ctx)`, in the root's check, since that is the one that sees every held part (draft, "Reading a held Program in a check").

## 4. Facts about another Program

- **Held parts** (for the check): read from `record.part`, whose keys are the Program names (record.md: a `program()` slot is keyed by the Program's name). I used `Object.keys(record.part)`, not `Object.keys(ctx.programs)`, because the draft does not say `ctx.programs` can be enumerated. Could: yes, by record.part.
- **Each port of a held part:** `ctx.programs.<p>.out.<n>`, read by name after I list `Object.keys(ctx.programs[p].out)`. **Guess:** the draft gives `out` as an object by member name but does not say it is enumerable. Could: yes, as a guess; if not enumerable, the check cannot find a `to` family without knowing its name.
- **A family is a `to` family:** `port.family === "to"` (draft, "Reading a held Program in a check": `family: "each" | "to"`). Could.
- **A `to` member's members and its target:** `port.members[m].to` gives `{ part, side: "in", name }` (draft). I use it to name the input a member goes to, in messages and in the "fed twice" check. Could.
- **My handles:** the record form of a handle, `{ part, side, name, member? }` (draft, "What a workbench Program writes"; record.md). Could.
- **Not read:** a held part's `in` seam text. The check does not compare seams: `ctx.programs` gives seam text, but the draft defines no "fits" relation for it, and exact equality would wrongly refuse Event inputs with defaults (draft, "A default for an Event input's field"). So the seam fit is left to the kit.

## 5. Where the draft or the pages made me guess

1. **The `to` member handle.** Draft, "An output per input your Program names": "Its handle is `<part2>.out.<port3>.<part>.<input>`". I wrote `beat.out.sends.lead.note`, so the handle object must expose `lead`, then `note`. The draft shows this form, but not how the kit builds it, so I guessed it is a nested property.
2. **`handle` takes a member.** Draft, "A `handle(<side>, { of: "<ns>" })` argument takes a member." I used `handle("out", { of: "part" })` for both `wire`'s from-end and `leave`. The `of` is the screen's own `program()` namespace, which the family's owner belongs to. Guess: `of` names the screen's namespace, not the family's.
3. **`.wireEach`.** Draft: "for each member of the family that no `.wire` of this Program starts from". I assumed a member with `.leave` is also skipped. The draft does not say this, because it has no `leave`.
4. **The warning.** Draft, "What the kit checks": "A `to` member that no wire and no `.wireEach` carries anywhere: a warning". I read "carries" as "delivered by". I also assumed the warning is not raised for a member my `leave` names, which the kit cannot know about. This is a gap: see section 6.
5. **Dialect names.** Draft, "`program("<ns>", { dialect: "<Dialect name>" })`". The pages I was given name no Dialect for `tone`, `drums` or `loops`, so I did not restrict the `program("part")` slot.
6. **The record of an unnamed decl slot.** record.md: "Any other decl slot becomes a list of its calls' arguments (a call with several specs ... is a list inside that list)." I read `record.wire` as a list of `[from, to, opts?]`.
7. **Error code letter.** codes.md: "one letter of your own and three digits. `B C D H J K L N P S U V W` are reserved." I chose `X`, which codes.md does not list as used.
8. **`lang.runtime.js` has no runtime.** The rules let a language with no runtime say so. I assumed a delivery's "one step late" is the wire's `delay` option, not something a runtime of mine must do (API.md wire options; draft, Part 3).
9. **`$`.** The START template is `export default ($) => …`. My program has no params, so `$` is unused. I kept the template form.

## 6. What I wanted to write and could not

1. **A way to leave one member undelivered that the kit understands.** I wrote `.leave(...)` as my own construct. But the kit's `.wireEach` expansion (draft) does not know it: a `wireEach` would still wire `pad.note` to `pad.in.note`, and the kit's undelivered-member warning would still fire, because nothing the kit sees says "on purpose". **Smallest change:** a `leave` for a member in the wire API, which `.wireEach` respects and which silences that warning.
2. **A seam-fit check of my own.** A delivery's two ends "do not fit" is the kit's wire check (S codes), but my Grammar's check cannot run it: it sees seam text, and the draft has no fit relation for `ctx.programs`. **Smallest change:** a `fits(<out>, <in>)` function on `ctx.programs`, or a wire check that my Grammar can call.
3. **The kit's `wire` check at my Grammar's build.** My screen's Program does not yet make kit wires; `wire`/`wireEach`/`leave` are records that a glue expands. I could not check that the glue's expansion matches my check, because `compose/README.md`, where the glue is described, is not in this folder (API.md links it). This is a gap in the kit's pages, not a choice.
4. **The three other languages' pages.** `tone`, `drums` and `loops` are described only in `task.md`. I used the forms written there (`plays`, `ring`, `mark`, `wave`, `pad`). I could not check whether `plays` can be repeated, or what a `mark`'s values look like against an event's seam. I assumed `.plays` is repeated once per instrument.
5. **How long a step is.** The `delay: true` option is "one step late", but the kit does not say how long a step is for a screen with no clock of its own (the draft's `.clock(...)` is a glue's call, and I did not read compose/README.md).

## 7. Who is in control

- **Nothing in my three files runs.** The screen has no runtime. A delivery happens only when a glue (the kit's `compose`, not read) turns the screen's record into wires. Until then, `.wire`, `.wireEach` and `.leave` are data.
- **`.leave` is only honoured by my check, not by the kit's `wireEach` expansion.** If the glue expands `.wireEach` by the draft's rule, file 3 delivers `pad.note` to `pad.in.note`. Whoever writes the glue must read my `leave` record.
- **The one-step-late delay** depends on the workbench's clock (the draft's `.clock(...)`, set by the glue), not on the screen. A screen author cannot change the length of a step by editing a line in the screen.
- **What loops delivers is set by loops.** Adding a `.mark` in the loops Program adds a `to` member; my check then refuses the screen until a line delivers or leaves it (X002). Removing a mark removes a member, and any `.wire` or `.leave` that named it is refused (B003, kit). A screen author cannot make loops send less or more with one line in the screen.
- **A part must be `.part`ed to be a delivery's end.** A Program that loops holds (through `plays`) but the screen does not `.part` is not an end the screen can name. Its author cannot change this by editing one line of loops.

## 8. Mistakes refused

| Mistake (task.md) | What refuses it |
|---|---|
| A delivery from something a part does not send | The kit: `.out` name not declared, or a member the family lacks, is B003 with a did-you-mean (draft, "What the kit checks": "A member the family lacks ... B003"). A family where a member is needed is B004. Not my check. |
| A delivery to something a part does not take | The kit: an `.in` name not declared is B003 (draft, Part 2: "A member the part's Dialect does not declare: B003"). Not my check. |
| A delivery whose two ends do not fit | The kit's wire check (S codes, draft "What the kit checks": "A wire's two ends that do not fit"), **when the glue turns the screen into wires**. My Grammar does not check it: see section 6.2. |
| Something delivered to a part the screen does not hold | The kit: `handle("in", { of: "part" })` of a Program not in the `part` namespace is B003, resolved forward (draft, Part 2). Not my check. |
| One thing a part takes fed by two deliveries | **My check, `X003`**, which reads `record.wire` and the `wireEach` expansion: each delivery's input is `to`, counted once. The kit also refuses an input wired twice (S code) once the glue makes the wires. |
| Something a loops sends that no line delivers, unless the person says to leave it | **My check, `X002`**, which reads `ctx.programs.<p>.out.<n>.family` and `members`. The kit's own warning (draft, "A `to` member that no wire and no `.wireEach` carries anywhere") does not fire when a `.wireEach` is present (it is taken as delivering), and it cannot see my `leave`. |

Additional refusals my check makes, not in task.md:

- `X001`: a member both `.wire`d and `.leave`d.
- `X004`: `.leave` of a port rather than a member.
