# The task: a language for one screen that makes several Programs run together

Build, on paper, a small language with the kit. A Program in it holds Programs written in other people's languages and delivers what one sends to what another takes. It is the only kind of Program that makes Programs run together. You write the Dialect, the Grammar and three files; nothing is run. Leave what the screen shows out.

`draft-api.md` has a section on what a Program of such a language writes. You are writing the language itself: take that section as the draft's proposal for it, write the Grammar that would give a person those calls or better ones, and say in your report where you changed it and why.

What a person says with it:

- **Parts.** A screen holds parts. Each part is a Program of another language (the three below, or any other built with the kit).
- **Deliveries.** What one part sends reaches what another part takes. A delivery may arrive one step late. A person must be able to deliver everything one part says it sends in few words, and also to treat any one of those things differently from the rest, or to leave one undelivered on purpose.

The other languages, as their own pages describe them (you do not write these):

- `tone`, imported as `import { tone } from "tone"`: `tone("<name>").wave("<sine | saw>")`. Input `note`, an event of `{ pitch: a number, velocity: a number, 1 when left out }`. Output `audio`, a value.
- `drums`, imported as `import { drums } from "drums"`: `drums("<name>").pad("<kick | snare | hat>", { decay: <seconds> })`. Input `hit`, an event of `{ drum: "kick", "snare" or "hat" }`. Output `audio`, a value.
- `loops`, imported as `import { loops } from "loops"`: `loops("<name>").plays(<an instrument's Program>).ring("<ring>", { beats: <n> }).mark("<ring>", <an event input of an instrument it plays>, { <the values to send> })`. It holds the instruments it plays and runs none of them. It has no fixed list of outputs. Its outputs, together called `sends`, follow its Program: there is one for each different input its marks name, and each carries exactly what that input takes. A `loops` Program whose marks name one tone's `note` and one drums' `hit` has two outputs; one whose marks name nothing has none.

The three files:

1. A `loops` that plays one `tone` and one `drums`, and both receive what its marks send.
2. A `loops` that plays two `tone`s and one `drums`. Everything is delivered as the marks say, except that the `drums` receives its hits one step late.
3. A `loops` that plays two `tone`s and one `drums`, and a third `tone` that the `loops` does not play. What the marks send to the first `tone` goes to the third `tone` instead; what they send to the second `tone` is left undelivered on purpose; the `drums` receives its hits as the marks say.

Mistakes to refuse or warn of, each with a message that says what to write: a delivery from something a part does not send, or to something a part does not take; a delivery whose two ends do not fit; something delivered to a part the screen does not hold; one thing a part takes fed by two deliveries; and something a `loops` says it sends that no line of the file delivers, when the person did not say to leave it. Say for each whether the kit, the draft's rules or a check of yours catches it, and what your check reads to know.
