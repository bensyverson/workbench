# The task: a language for workbench clients, built with the kit

## Background

A **workbench** is one page in a browser where a person works in one or more small domain languages and sees the result live. Such languages exist for plotting curves, for synth voices, for lens designs, for tile games, for page layout. Three things make a workbench.

**Packages.** Each language comes as a finished package, written by someone else, that you cannot change. A package can check and run a program written in its language. It declares, by name:

- the inputs it takes and the outputs it gives while it runs. Each is either a value read on every step, or a stream of events;
- its knobs: named values, each with a range, that can be changed while it runs;
- its views: finished web elements, each showing something about the running program (a picture, a meter, a table).

One page may run several programs at once, some of them in the same language.

**The core.** A library with no interface of its own. It holds each program's text, checks it, and runs all the programs together, step by step, on a clock. A run is deterministic and the core records everything that goes into it, so a run can be paused, moved back to an earlier moment and replayed. At any moment the core can say: the problems in each text, with their positions; each knob's value; each output's latest value; a log; where the run is in time; whether it is running, paused or broken. It can be told to: replace a program's text, set a knob, send an event, pause, resume, move to an earlier moment, start over. It draws nothing.

**A client.** Everything a person sees and touches. Clients differ a lot. The usual one looks like a small IDE: a text to edit, the result beside it, a list of problems, the knobs, a way to pause and step back. Another is a player that shows no text at all. Another puts two programs side by side.

Today a client is hand-written web code, a few thousand lines of it. We want a client to be a short **description in a language of its own**, which a program reads and turns into the working page over the core. Most of the writers will be AI agents, small models among them, working from one reference page; people will read what they write and alter it.

## Your task

Build that language with the kit: a Dialect and a Grammar, as `docs/kit/START.md` teaches, and six clients written as Programs in the builder the kit generates from them. You build the language and write in it. You do not build the program that turns a client into a page, the core, or a package: what a client does when it runs is out of scope, so your language needs no runtime. What can be written, what each thing means, and what is refused are yours to decide.

The packages named below do not exist as files. Each is described by what it declares, and how a client names a package, a program and the things a package declares is part of your design.

The kit's documentation also describes how packages are wired together today (a glue program, `kit/compose`) and the page that plays them. Those pages are not in your folder, on purpose: the language you are building stands in their place.

The first five clients are described by what a person gets; how your language says it is yours to decide.

1. **The usual.** One package, `plot`, a language for curves (one view, `graph`; one knob, `zoom`; one output, `area`, a value). A person edits the text on the left and sees the graph on the right, with the problems under the text, the zoom knob, and a way to pause and step back.
2. **The usual, altered.** The same as 1 with two changes: the problems share their place with the log, one shown at a time; and beside the graph is a readout of `area`'s latest value.
3. **A synth.** Three packages. `voice`: an event input `note`, a value output `signal`, knobs `cutoff` and `depth`, a view `face`. `keys`, a step sequencer: an event output `played`, a view `grid`. `mixer`: value inputs `a`, `b` and `c`, a value output `mix`, a knob `level`, a view `meter`. The page runs three voices, called lead, pad and bass, each with its own text, plus one `keys` program and one `mixer` program. What `keys` plays goes to the lead only, as its notes. Each voice's signal goes to one of the mixer's inputs. One depth knob on the page drives all three voices' depth; each voice's cutoff is its own and sits beside that voice's face. On the left, one editor that switches among the five texts; on the right, the three faces stacked, with the meter under them; the grid across the bottom; a way to pause and step back.
4. **A classroom page.** `plot` again, two programs: the teacher's, which the person cannot edit, and the student's, which they can. They sit side by side, each text over its own graph. One zoom knob drives both. One time slider moves both back and forth together. The problems list shows the student's problems only. A reset button puts the student's text back to how it started.
5. **A player.** The synth of 3 with no text and no problems shown anywhere: the grid and the meter fill the page, with one large level knob. It starts running when the page opens. If the run breaks, the page shows the one line "Something went wrong" and nothing more.
6. **One of your own.** The client that stretches your language furthest while still fitting it. In your report, describe in a sentence or two a client your language cannot say.

## What `./check.sh` does

It loads `client.dialect.js` and `client.grammar.js` with the real kit, builds every Program under `examples/` through the builder the kit generates (with your Dialect's own checks), and lowers any lambda a Program holds. Each problem prints as `<file>:<line>: <code> <message>`, then a `fix:` line. It does not run a client and sees no page.
