# DMG in Bench: the plan

*2026-12-14 · plan · leaf `a5nsiD`, the founding example rewritten in Bench. Not yet imported.*

**Headline: the rewrite needs no kit work.** A probe shows the whole loop working today: a Program holds its art and its rules as lambdas, `step` composites a 160x144 picture, and `wb run` drives it, reads its state and writes its frame as a PNG. All the new code is one example package. What is left is a design question (what the Program looks like) and how much of the original to keep.

## The original

The original is one HTML file, [the DMG workbench](2026-11-23-dmg-workbench.html), read closely in [the 2026-11-23 read](2026-11-23-dmg-workbench-read.md). It is **not a Game Boy emulator**: it is a workbench for *writing* small games under a Game Boy's limits (160x144, four shades, 40 sprites, 10 to a scan line). The person writes one builder chain in JavaScript, with sprite art drawn in text and behavior in lambdas, and plays the result beside the code. `a5nsiD` says it needs "a CPU-tier emulator core"; it does not. (`examples/chip8` already shows Bench doing an emulator.)

The `js-gallery-final` tag holds only the kit's DMG dialect and the `scripts/dmg-*` tools, no gallery entry. The HTML file in `project/` is the thing to compare against.

## What is kept and what is cut

| The person could | Today in the Rust kit | Plan | What a cut loses |
|---|---|---|---|
| Edit the game beside the running screen | editor, rebuild on edit, diagnostics pane | keep | |
| See the screen in four shades, crisp and scaled | `image(w, h, rgba)` in a framed view | keep | |
| Play with arrows, X, Z, Enter; an on-screen pad | `.buttons` Control with `keys:` and `gamepad:`; `hold(…)` | keep | |
| Draw sprites and tiles as rows of text | strings; Bench has no multi-line string, so art is a list of rows | keep | the editor's tinted digits |
| Write behavior: per-thing updates, timers, events | builder lambdas | keep, reshaped (below) | |
| Tune with sliders | `param(…)`, `to:` Controls | keep | the separate "live" and "build-time" kinds |
| Run, pause, step, restart | the timeline | cut their own buttons | nothing |
| Change speed 0.25x to 4x | no | cut | slow motion; step and scrub cover debugging |
| Let a bot play | a lambda in the package | keep, small | |
| Watch events, poke the live world from a console | timeline, debugger, `wb run` `expect state=` | cut | typing a change into a running game; edit the Program instead |
| See OAM and per-line use, with sprites dropped at 10 | package code | keep as one panel, with the drop | the VRAM, WRAM and ROM rows |
| See the Graph and IR views | no | cut | a picture of what calls what |
| See the C it would compile to | `wb export c` writes real C that compiles; the original's did not | cut the view | reading C in the page |
| See every tile and its bytes | no | cut | learning the 2bpp format |
| Hear square and noise beeps | `.audio` clock exists | **decision** | |
| Switch palettes, overlays, scale, theme, layouts | the kit's dock and theme; a `.choice` for palette | keep palette; cut the rest | grid and box overlays |
| Learn from 22 presets and their notes | book pages; package examples | three games and a short book (**decision**) | the step-by-step lessons |
| Ask an agent with one `eval` tool | the kit's agent and `wb run` | the kit's | |

## The shape of the Program (to be dogfooded)

The probe's shape, which the design leaf starts from. The package declares a fixed world and the Program writes rules as lambdas from world to world:

```
export record Thing { art: Art, x: int = 0, y: int = 0, alive: bool = true, ttl: int = 0 }
export record World { frame: int = 0, vars: [Var: int] = [Var: int](), things: [Thing] = [], a: bool = false }
export union Rule { every(frames: int in 1...600, run: (World) -> World) }
export builder Game { art: [Art: String], var: [Var: int], spawn: [Thing max 40], rule: [Rule] }
```

```
pub let <game> = Game()
  .art(<art>, <rows>)
  .var(<var>, <n>)
  .spawn(art: <art>, x: <n>, y: <n>)
  .every(frames: <n>, run: (w) => {
    var next = w
    next.vars[<var>] = (next.vars[<var>] ?? 0) + 1
    return next
  })
```

What the probe found about this shape:

- `Art` and `Var` are declared names, so a typo is refused with the nearest one, which the JavaScript original needed a Proxy to do.
- A rule's trap stops the run with its line and column in the Program (`N015 … step trapped: index … at probe.bench:19:21`).
- A function cannot sit in a plain record (`A032`), only in the builder or a union case, although MODULES.md `[value.holds-functions]` says "a record item" of a builder value may hold one. Use the union case; the wording is a small doc or checker issue.
- A lambda takes no `inout`, so every rule reads `var next = w … return next`.
- A top-level helper function in a Program cannot name a declared name (`A001`); pass it as an argument.
- A state-holding `Rng` cannot be handed to a lambda as `inout`; the package keeps its own seeded generator in the `World`.

The alternatives: **a game is a package** (its own `State` and `step`, as `examples/chip8` is, with a shared library for drawing): the most expressive and no new shape to learn, but the Program shrinks to a few settings and the founding example stops being a language. **Rules as data only** (`.every(…).spawn(…)`, no lambdas): the most checkable, but the vocabulary grows with every game.

## Cost

Measured on an M5 Pro with a throwaway probe package, not kept (160x144 background, 8 sprites of 16x16, one rule, 60 ticks a second):

- compiled wasm, V8: 0.14 ms a step (`node --no-liftoff scripts/interp-speed/program-step.mjs game:60:<probe>.bench:<package dir>`, the wasm runner built as `scripts/interp-speed/README.md` says);
- tree walker: about 27 ms a step (`wb bench play --engine tree --until 3 --last --hash-every end`), so the page must be on the compiled engine;
- the frame as written by `wb run` `shot`: 92 KB of RGBA.

An M1 Air at twice the time is far inside 16 ms. **Not measured:** what sending and painting a 92 KB image each frame costs in the page. `examples/reaction-diffusion` already draws a larger one. The first build leaf measures it.

## Serving more than DMG

Nothing is added to the core, Bench or the view vocabulary. The package is an example's own, so its words (sprite, tile, OAM) stay out of the kit. The design leaf's dogfood includes a non-game leg (a small status board on the same screen) to show that the grammar's words are a screen's and not one game's. Under the debugging lens, the parts that earn their place are the ones an agent can check: `expect state=`, `shot`, the located trap and the per-line budget.

## Decisions

> **Ruled by Ben (2026-12-14), and the tasks below rewritten to it.** (1) The Program holds art and rules; the package's builder says how they assemble. (2) DMG ships without audio, but that is "a notable oversight": audio is its own task after the gallery entry, not a backlog item. (3) Whack-a-mole first, and at least one unrelated type, snake, to show the package is general enough; the dodge game is dropped, so a gate test covers the 10-per-line limit. Imported under `a5nsiD`; the tracker holds the current version.

Each has a recommendation; the first is the one that needs Ben (a taste question about the system's design).

1. **What carries the game?** Recommended: the Program (art and rules as lambdas). Pick "a game is a package" if the blind legs cannot write rules without fighting `var next = w`. Pick rules-as-data if agents write wrong lambdas that check clean.
2. **Sound?** Recommended: cut it, and park it in `backlog.md`. It helps no one debug, an audio clock makes the game wait for a first click, and the default ring puts beeps about 170 ms late. Keep it if the demo feels dead without beeps.
3. **Which games?** Recommended: three with original art: a whack-a-mole (the founding game: board, timers, events), a snake-like (the background map as memory) and a dodge (many sprites, so the 10-per-line limit shows). Ship only the first if the gallery entry is what matters.

## Order

Design with blind legs, then the package with the first game, then the other two and the budget panel, then the book, the comparison and the gallery entry. Everything waits on decision 1.

```yaml
tasks:
  - title: "Draft the DMG package's API and dogfood it with blind legs"
    ref: design
    desc: |
      Why: the API is what agents will write games in, so it is used before it is built out (AGENTS.md, dogfood rule; project/dogfooding.md).

      What: a draft of the `dmg` package's types and builder, a hand-written whack-a-mole in it, and a findings doc from fresh agents (Sonnet and at least one Haiku) who get the draft, the kit's docs, a task and a check script (`wb bench check` plus a `wb run` script with `expect`). One leg writes a non-game on the same screen (a status board), to show the words are a screen's and not one game's.

      Start from the probe's shape in project/2026-12-14-dmg-in-bench-plan.md: declared `Art` and `Var` names, a `World` record, rules as union cases holding `(World) -> World` lambdas. A function may sit in the builder or a union case but not in a plain record (A032). Lambdas take no `inout`. Teach with placeholders, not copyable examples.

      Open: how a rule emits and handles events; per-thing data beyond fixed fields; a bot; how a background tile map is written and changed by a rule.

      Out of scope: building the renderer beyond what the legs need to run.
    criteria:
      - "A findings doc records each leg's wrong turns, guesses, wb calls errored and ok, tokens and wall time"
      - "The draft is changed for what the legs tripped on, and the doc says what changed"

  - title: "Build the dmg package and the whack-a-mole game"
    ref: build
    blockedBy: [design]
    desc: |
      Why: the first playable slice of the rewrite, and the proof of the design.

      What: `examples/dmg/` with its own package: four-shade art from rows of text, a background tile map, sprites (at most 40, at most 10 drawn on a scan line, the rest dropped, lower index first), a built-in pixel font for a score line, timers, rules, events, a seeded random draw, a `.buttons` Control (arrows, X, Z, Enter, gamepad) with an on-screen pad, a palette choice, and the game, with original art. A `.tick(seconds: 1.0 / 60.0)` clock; `step` builds the RGBA `Bytes` and the view only passes it to `image`.

      Seams: nothing in crates/, bench/ or web/ changes. If something must, stop and report it. Pause, step and scrub are the timeline's, so the package adds no buttons for them. The page must run it compiled; the tree walker is about 27 ms a step.

      Risk: sending a 92 KB image every frame has not been measured in the page. Measure it in a browser and, if it misses 60 a second on an M1-class machine, report before optimizing.
    criteria:
      - "A test in the gate drives the game headlessly and was seen red first: a hit scores, a miss does not, and an eleventh sprite on a line is dropped"
      - "`wb bench check` reports no findings, and `wb preview` exits 0"
      - "A live-page run reports the frame rate at 1400x900"

  - title: "Add the snake game, the bot and the budget panel"
    ref: more
    blockedBy: [build]
    desc: |
      Why: (Ben, 2026-12-14: at least one unrelated type, to prove the output is general enough) one game does not show that the grammar holds for more than itself, and the budget panel is where an agent sees a limit it broke.

      What: a snake-like game that keeps its body in the background map, with original art; a bot lambda with a toggle that plays for the person; a panel showing sprites in use, the most on one line and how many were dropped, also as `out` values a script can `expect`.

      Each game is a package example or a `pub let`, so the Run pane can open it. A change the games need in the package's API is a finding to report: it means the design leaf missed it.
    criteria:
      - "A gate test drives the snake game headlessly with `expect`, seen red first"
      - "The panel's counts are right on a sample with more than 10 sprites on one line"

  - title: "Write the DMG book, compare with the original and add the gallery entry"
    ref: ship
    blockedBy: [more]
    desc: |
      Why: `a5nsiD`'s criterion: it runs in the Rust page with no findings at 1400x900, is compared with the JavaScript version and has a gallery entry.

      What: a `book/` with a Quick Start whose `wb:` links play and tune the games; a `page` layout that puts the screen beside the editor; screenshots of the new page and of project/2026-11-23-dmg-workbench.html at the same size, with a short note of what differs and why (the plan's kept and cut table); an entry in examples/gallery/gallery.json and a published artifact.

      Note: the JavaScript gallery is already deleted (`r5jDw0` is done), so the original HTML file is the only thing to compare with.
    criteria:
      - "`wb run --book` and `wb run --layouts --size 1400x900` report no findings"
      - "Screenshots of the old and new pages are in project/ with the differences noted"
      - "The gallery lists it with a working artifact link"

  - title: "DMG audio: square and noise beeps, with a short ring for a game"
    ref: audio
    blockedBy: [ship]
    desc: |
      Why: DMG ships silent, which Ben called a notable oversight (2026-12-14).

      What: the games emit square and noise beeps from their rules, through the kit's existing `.audio` output. The page queues about 170 ms of audio (web/audio.js, RING_SECONDS), so a key press sounds about 175 ms late; about 50 ms at a quarter of it, which underran during a 100 ms main-thread stall (project/2026-12-07-audio-out-spike.md). Let a workbench ask for a shorter ring, and measure lag and underruns in Chrome or Brave and Safari. The setting is for any workbench, not a DMG special case (a non-game it serves: a metronome or a sonified data set).

      Open: how a workbench declares it; whether a `.tick` screen and an audio clock can live in one part or need two (probe first); the game then waits for a first click, so say what the page shows until then.

      Out of scope: music, sampled sound, audio in the C export.
    criteria:
      - "Both games beep, a `wb run` test asserting on the samples, seen red first"
      - "Key-to-sound lag and underruns are measured with and without the shorter ring, with the commands"
```
