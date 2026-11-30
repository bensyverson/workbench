# The core that outlives a run

*2026-11-30, session 26 (main thread), task `J8bvAx` of [the stage 5 plan](2026-11-30-stage-5-environment-plan.md). A design: nothing here is built. Input: [the host inventory](2026-11-29-host-inventory.md), rows marked "beneath", checked against `main.js`, `load.js`, `editor.js` and `editor-panel.js` as of `b0a25e6`. Names are open until built; the integrator's judgments are marked "passed over".*

**Ruled by Ben** ([the direction note](2026-11-29-workbench-in-workbench-direction.md)): preview switches the page, no live nesting; tools are arranged first.

## The gap

Today a session is one composed record and one run. What a person calls "the workbench" across a bad text or a new run lives in `main.js`'s closures (`input`, `current`, `hostProblems`, `tests`, `opening`) and in static elements of `index.html`.

## Core

A **Core** is the object that holds a workbench whether or not it runs. `createCore({ env, requestFrame, createSession })`, in a new `kit/core/`. No DOM, no Node built-ins, and it does not assume it owns the document, so a page may hold two.

| It holds | Lives until |
|---|---|
| Sources (package files, the workbench file or the preset named) and the loaded packages | another workbench is opened |
| The text and its undo history | another workbench is opened |
| Diagnostics | per slot (below) |
| Test results | another workbench is opened |
| The run (today's session), or none | the next text that a run cannot take |
| What each tool keeps (a draft, a selection) | another workbench is opened |

**The text and its history are the Core's, not the editor's.** A Grip release writes the text in an environment with no editor, and the history must survive the composition that placed the editor. `editor.js`'s model moves into the Core as it is. What is typed and not yet applied is the editor tool's, kept by the Core under that tool's address.

*Passed over:* history as the editor tool's own state. It would be right if nothing but the editor wrote the text.

A Core's status is one named value: `empty`, `loading`, `unbuilt` (the text has errors and nothing ran), `unrunnable` (built, a part has no runtime), `running`. A text that does not build keeps the run it had (today's rule, D52); `unbuilt` is only for a workbench with no run at all.

`kit/run` and `kit/page` give no notice of change (inventory F19). The Core does: `subscribe(listener)`, told which of `status`, `diagnostics`, `text`, `selection` or `frame` changed. It finds out by comparing after each of its own calls and each frame, as the view feed does now.

> **Built 2026-11-30, session 26** ([kit/core](../kit/core/README.md)). The Core does not make runs: `createSession` is handed in, and so is the render check (`env.renderCheck`), because both stay in `kit/page/host`. Selection and what a tool keeps are not built.

## Diagnostics

One shape (today's `HostDiagnostic`, which moves to `kit/core`) and one list, made of named slots in a fixed order:

| Slot | Is | Replaced |
|---|---|---|
| `host` | problems the host or a tool reported, refusals included | never; appended |
| `tests` | the package tests' | by each test run, and emptied by another workbench |
| `load` | the load's, with the render check's | by each load or installed text |
| `halted` | why the frame loop stopped | each look at the run |
| `page` | the page's | each look |
| `run` | the run's (rewound with the run) | each look |

`core.diagnostics()` returns the list, and a change notice comes only when it differs. Grouping by source and errors first are the viewing tool's. The module that keeps the slots is separate from the Core (`kit/core/diagnostics.js`), so it can be built and used by today's host first.

## Tools

A **tool** is a view with no Program behind it. It sits outside workbench time: not stepped, not hashed, nothing of its own in the log. The `page` part is the precedent for that.

**What it is handed** is facts by name, each plain data, only those it declares. The first are `diagnostics` and `selection`; `text`, `status` and `parts` come with the tools that need them. A panel tool is `layout({ <fact>: <value> }, ui)`, so its preview states are sample facts and need no Core.

**What it may do** is two classes, as the inventory found:

- **Act on a part** (a Control, a param, an edit, a Grip): the four sends a view has, naming the part. They are logged inputs.
- **Act on the Core** (`send: { act: "<action>", with: <data> }`): not logged, since a scrub cannot be an input in the log it moves. A closed, typed set, each with a record shape the Core checks, a refusal being a diagnostic. The first is `reveal { file, line }`, which sets `selection`; later `pause`, `step`, `scrub`, `apply`, `undo`, `redo`, `preview`.

**Tools never talk to each other.** One sets a fact through an action, another reads it. So a workbench can leave either out.

**A tool declares** what it reads and what it does, and the load check refuses an undeclared one. There is no permission system beyond that: a package's modules already run as trusted code.

Spelled when built (`CwSnJN`), and dogfooded then: how a manifest declares a package that is a tool and has no Grammar, and how `.show` places it. The recommendation is `import <name> from "<package>"` and `<name>.view.<view>` in `.show`, with no `.part`. *Passed over:* new reserved strings beside `"diagnostics"`, which a package cannot add to.

## The shell

The shell is the host's own code: it is not a package, no Program places it, and it cannot be broken by a workbench. It draws the environment when there is one, and the **floor** when:

- the environment does not load or build, or one of its views throws while it is being placed;
- the person asks for it (always offered).

The floor is a plain list of `core.diagnostics()`, the text in a text box with Apply, Undo and Redo, and the status. It uses no tool package, so a broken diagnostics tool does not hide the diagnostics. Today's `index.html` panes are the floor's ancestor and, until `1TmpOf`, still the default environment.

Keys, the unlock gesture and devices are the shell's to route, to the Core in front (D69).

## Preview

Preview opens a **second Core** on the design's text and packages and brings it to the front. The first Core is paused and kept, with its text, history and tool state; the shell adds one control, Back, which closes the second and resumes the first. A design that does not build shows the second Core's floor, with Back still there.

*Passed over:* one Core that loads the design and later loads the author's text again. It loses history and tool state unless both are saved and restored. It would be right if two Cores cost too much memory, which is not measured.

## Build, in order

| Task | What | Done when |
|---|---|---|
| `gk3KRG` | `kit/core/diagnostics.js`: the shape, the slots, the list, the change notice. `main.js` `showDiagnostics` draws from it | the panel is drawn from the one call; tests red first |
| `CwSnJN` | The diagnostics tool: the tool declaration, the `diagnostics` fact, `reveal`; the editor scrolls to `selection` | as filed |
| new | `createCore`: the load, the text and history, the tests and the run move from `main.js` into it; `load.js`, `sources.js`, `editor.js`, `text-file.js` move to `kit/core/` as a move-only commit first | `main.js` holds no workbench state; a headless test opens a bad text, applies a good one and sees a run, with the history intact |
| `1TmpOf` | The default environment, the floor, preview with a second Core | as filed |

The diagnostics tool does not wait for `createCore`: it needs one fact and one action, which the host can serve until then.

**Served beyond the founding workbenches:** `examples/survey`'s environment, and a teaching page that shows a text and its output only (no editor: the Core still holds the text).

## Not settled here

- `session.js` stays in `kit/page/host`. It moves when a tool needs a fact only it has.
- What a tool keeps is a seam with one user (the editor's draft). Its form is the editor tool's task.
- Whether a workbench's text rewinds with its run stays as today (it does not, D22).
