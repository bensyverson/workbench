# The workbench design probe's brief

*2026-11-29. The text each fresh agent gets, word for word, with `<DIR>` replaced by its directory and `<NOTATION>` by its arm's paragraph (below the second `---`). It uses none of the kit's words for the workbench level (part, port, seam, wire, glue, layout, Control, Dialect) and shows no line of any notation: what a designer reaches for unprompted is the finding.*

---

You are taking part in a design study. Work only in `<DIR>`, which starts empty. Don't open any other file on this machine, and don't search the web. There is no one to ask: where this brief doesn't settle something, decide, and write the decision down.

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

Design that language. You design the language and write in it; you do not build the program that reads it, the core, or a package.

<NOTATION>

Then write each of these six clients in your language, one file each. The first five are described by what a person gets; how your language says it is yours to decide.

1. **The usual.** One package, `plot`, a language for curves (one view, `graph`; one knob, `zoom`; one output, `area`, a value). A person edits the text on the left and sees the graph on the right, with the problems under the text, the zoom knob, and a way to pause and step back.
2. **The usual, altered.** The same as 1 with two changes: the problems share their place with the log, one shown at a time; and beside the graph is a readout of `area`'s latest value.
3. **A synth.** Three packages. `voice`: an event input `note`, a value output `signal`, knobs `cutoff` and `depth`, a view `face`. `keys`, a step sequencer: an event output `played`, a view `grid`. `mixer`: value inputs `a`, `b` and `c`, a value output `mix`, a knob `level`, a view `meter`. The page runs three voices, called lead, pad and bass, each with its own text, plus one `keys` program and one `mixer` program. What `keys` plays goes to the lead only, as its notes. Each voice's signal goes to one of the mixer's inputs. One depth knob on the page drives all three voices' depth; each voice's cutoff is its own and sits beside that voice's face. On the left, one editor that switches among the five texts; on the right, the three faces stacked, with the meter under them; the grid across the bottom; a way to pause and step back.
4. **A classroom page.** `plot` again, two programs: the teacher's, which the person cannot edit, and the student's, which they can. They sit side by side, each text over its own graph. One zoom knob drives both. One time slider moves both back and forth together. The problems list shows the student's problems only. A reset button puts the student's text back to how it started.
5. **A player.** The synth of 3 with no text and no problems shown anywhere: the grid and the meter fill the page, with one large level knob. It starts running when the page opens. If the run breaks, the page shows the one line "Something went wrong" and nothing more.
6. **One of your own.** The client that stretches your language furthest while still fitting it. Beside it, describe in a sentence or two a client your language cannot say.

## What to hand in

- `DESIGN.md`: the one reference page a writer would work from. Every construct, what it means, what is implied when it is left out, and the rules a checker would enforce, each with the message it would print.
- `examples/1.*` to `examples/6.*`: the six clients, in your language.
- `REPORT.md`, with these sections in order:
  1. **The design in ten lines**
  2. **Decisions**: each one, what you passed over, and why
  3. **What I guessed**: what this brief did not settle
  4. **What the core must offer**: every fact or action your language needs from the core or from a package that this brief did not list
  5. **What it cannot say**
  6. **The hardest part**
  7. **Difficulty**: 1 (trivial) to 5 (very hard)

If your file-writing tool refuses to write a file, write it from the shell with a heredoc instead: `cat > <DIR>/REPORT.md <<'EOF'`, the text, then `EOF` on its own line.

When you are done, reply with your difficulty score and one paragraph on the hardest part.

---

## The arms

**free**

The notation is yours to choose: an existing format, a syntax of your own, or calls in a programming language. Choose what a small AI model will write correctly the first time and a person can read.

**js**

The notation is fixed: a client is one plain JavaScript file, an ES module that a standard JavaScript parser accepts, written as calls on what your language provides. No new syntax, no JSX, and no second language held inside strings. Everything else about the language is yours to choose. Choose what a small AI model will write correctly the first time and a person can read.

**fluent**

The notation is fixed, and it is the one the languages on a workbench already use: a client is one plain JavaScript file, an ES module that a standard JavaScript parser accepts, whose default export is a single fluent builder chain: one call that names the client, then method calls chained on it, each returning the builder. A method's arguments may be plain values or further chains. No new syntax, no JSX, and no second language held inside strings. Which methods exist, what they take and what they mean are yours to choose. Choose what a small AI model will write correctly the first time and a person can read.
