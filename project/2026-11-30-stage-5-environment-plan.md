# Stage 5: the environment as parts, and a layout an agent can preview

*2026-11-30, session 25 (main thread). Stage 5 of [the workbench language plan](2026-11-29-workbench-language-plan.md), task `a8HRUF`. The tasks below were imported under `a8HRUF` on this date; change them with `job edit`, not here.*

## The goal

A workbench's own environment (the diagnostics, the editor, controls, the transport) is made of parts that a workbench Program arranges, over a core that does not need a page. A different environment is a different Program over the same core.

## What is ruled

By Ben; the words are in [the direction note](2026-11-29-workbench-in-workbench-direction.md).

- **Preview switches the page** to the designed workbench, with a way back. No live nesting.
- **Arrangement first.** The Program chooses, wires and lays out whole tools. The door stays open to a layout and interaction language that specifies a tool's insides (rows, columns and so on), which "would clearly be preferable", with prebuilt components so each workbench does not start from nothing.
- **An agent writes environments** by default. **The agent should easily preview a component**, ideally without a browser engine (2026-11-30: "which I think would be possible with our simplified layout DSL").
- **The core works on any platform.** Tools such as Woodcase and `sleepy` are optional enhancements (2026-11-30: "Ideally the core of the workbench is usable on any platform, and things like Woodcase & Sleepy are progressive enhancements / optional").

## The integrator's decisions

Each is open to overruling.

- **`.pen` is a source of ideas, not the format.** This keeps [the M4 UI decision](2026-11-25-m4-ui-decision.md). Taken from it: frames with a direction, gap, padding and alignment; fixed, fit and fill sizing; themed variables; components with slots; roles with states. Its names are used where they fit, so an importer stays possible. `.pen` itself would be right if people drawing environments became the main route.
- **We solve the layout ourselves.** The layout vocabulary is only as large as a small solver in `kit/` (no Node built-ins) can place, and the page gives every box the solver's size.
  > **Corrected 2026-11-30** by [the preview spike](2026-11-30-preview-spike-findings.md): this first said the page draws the same boxes with CSS. Letting CSS size boxes from their text would let a font difference move other boxes, so the solver also wraps and truncates the text, and no box takes its size from the browser. A preview also lists characters it cannot measure or draw.
- **A check over fixtures guards against drift.** Passed over: previewing through a browser engine, which needs a dependency or a host that has one.
- **The preview is part of the contract from the first component.** A component declares the states it can be previewed in, with their data. A preview says where each box landed and lists problems (overflow, clipped text, a zero-size box). The text form comes first; a picture is added if the spike finds a cheap one. A render view already is a pure function from state to markup that runs in Node; what a preview of one lacks is geometry, so a web-code tool previews as a box of its declared size with its markup.
- **Four rules keep full specification open.** A tool is a component with declared inputs, events and theme variables, so its insides can change language without changing anything around it. The `.show` tree grows new node kinds and is not replaced. No tool hard-codes a color. Small pieces (list, row, button, field) ship beside whole tools.
- **Preview has two levels.** The core's, wherever JavaScript runs: boxes and problems from the kit's solver. Optional: `sleepy` (a headless WebKit browser) shots the real page, web-code tools included, and its element geometry checks the solver. No core check or test may need it. A `.pen` export is not a preview path: Woodcase would be a third reading of the layout, showing neither the page nor the solver. It would earn its place if a person wanted to take a layout into Pen.

## The order, and why

1. **Two things can start now, side by side.** The layout and preview draft (with a spike on text measurement) is the new risk Ben asked for. The core object that outlives a run is the hardest known obstacle ([the host inventory](2026-11-29-host-inventory.md), *The hardest single obstacle*).
2. **Then one tool**, diagnostics, as a package on that core.
3. **Then the default environment** as a workbench Program, with preview of a design by switching the page.

The later leaves are named and thin: the two drafts decide their shape.

**Served beyond the founding workbenches:** the environment of `examples/survey` (data), and a teaching page that shows a text, its output and nothing else.

```yaml
tasks:
  - title: "Draft the layout and preview language, with a spike on measuring text without a browser"
    ref: layout-draft
    desc: |
      Why: Ben ruled that tools are arranged first, with the door open to a layout and interaction language for their insides, prebuilt components to start from, and an agent that can easily preview a component, ideally without a browser engine. This draft says what that language is before anything is built.

      What: a dated draft in project/ saying (1) the layout nodes and props: direction, gap, padding, alignment, fixed/fit/fill sizing, scroll, text, and how today's `.show` tree (split, tabs, stack with shares; kit/workbench/README.md, "The page tree") grows into it; (2) theme variables; (3) a component: inputs, events, slots, preview states with their data; how rows repeat over a list and how a piece is shown only sometimes; (4) what a preview prints (boxes, problems, optionally a picture).

      Already decided: `.pen` (../woodcase/) is a source of ideas and names, not the format. The kit solves layout itself, in kit/ with no Node built-ins, and adds no dependency. The language is only as large as that solver can place. Details and links: project/2026-11-30-stage-5-environment-plan.md.

      Spike first: can text be measured closely enough with no browser (a monospace face with known advances, a table of widths, or truncating single-line boxes)? Can a picture be written with no dependency (for example a PNG with a bitmap font)? Agents can look at a PNG and not at SVG source. The spike's code is disposable.

      Out of scope: building the language; interaction beyond what the diagnostics tool needs (name the rest). Open, the agent's call: spellings, the preview's format. A taste fork about the language's design goes to Ben.
    criteria:
      - "A dated draft in project/ covers the four points, and the spike's answers on text measurement and pictures name their commands"
      - "The diagnostics tool and one panel of a non-game environment (examples/survey) are written in the draft's language"
  - title: "Dogfood the layout and preview draft with blind legs"
    ref: layout-dogfood
    blockedBy: [layout-draft]
    desc: |
      Why: AGENTS.md rules that a design agents will use is tried by fresh agents before it is frozen. Ben's requirement is that an agent can easily preview a component.

      What: blind legs, Sonnet and at least one Haiku, never Opus, each given only the draft docs, a task, rules and a check script (and the spike's preview, thrown together enough to run). Tasks: build a component, preview it, find and fix a planted layout fault from the preview alone. At least one leg is not a game. Record where the docs misled, what was guessed, and the size of any massage.
    criteria:
      - "A dated findings doc with per-leg results, and the draft revised or the reasons it was not"
  - title: "Design the core that outlives a run"
    ref: core-design
    desc: |
      Why: nothing in the kit lives longer than a run. The text and its history, the draft, the diagnostics of a load that failed and the loaded packages live in kit/page/host/main.js closures and static HTML. An environment composed as a Program would be placed by the text it edits, so a core must keep that state when the composition dies, and a minimal shell must always be able to show the text and its diagnostics (project/2026-11-29-host-inventory.md, "Judgments").

      What: a short dated design: the object that holds text, packages and diagnostics with or without a run; what a tool part is handed and may do (tools sit outside workbench time; the `page` part is the precedent); the shell floor; how Preview switches the page to a design and back. Ruled: preview switches the page, no live nesting; new core code does not assume it owns the document. The inventory's rows marked "beneath" are the input; part of the host may have changed since it was written, so check what a row cites.
    criteria:
      - "A dated design in project/ with the seams the diagnostics tool needs and the build leaves detailed"
  - title: "Give diagnostics one list below the host"
    ref: diagnostics-seam
    blockedBy: [core-design]
    desc: |
      Why: the first tool to move out is diagnostics, and today kit/page/host/main.js `showDiagnostics` merges six lists in three shapes (inventory rows D18, D56, fact F5). What: one call in the library, below the host, that returns them in one shape and says when they change, where the core design puts it; the host uses it. Tests first. Out of scope: the panel itself.
    criteria:
      - "The host's diagnostics panel is drawn from the one library call, shown by tests seen red first"
  - title: "Move diagnostics out as a tool package"
    ref: diagnostics-tool
    blockedBy: [diagnostics-seam, layout-dogfood]
    desc: |
      Named, to be detailed from the two drafts. The diagnostics view becomes a package a workbench Program places, with declared inputs, events, theme variables and preview states (the four rules in project/2026-11-30-stage-5-environment-plan.md). Whether its insides are web code or the layout language is decided by what the dogfood shows and what is built by then.
    criteria:
      - "A workbench places the diagnostics tool by name, and its preview states can be previewed without a browser"
  - title: "The default environment as a workbench Program, previewed by switching the page"
    ref: default-env
    blockedBy: [diagnostics-tool]
    desc: |
      Named, to be detailed after the first tool. The default environment is a workbench Program shipped with the kit that a person can copy and change; it is implied when a workbench names none, so composing three packages never means composing an environment. A design is previewed by switching the page to it, with a way back through the shell. Includes the preset chooser Ben asked for on 2026-11-29 (a select in the top bar, simple to complex, optional dividers; the note on task a8HRUF), and the package declaration of that order, dogfooded with a non-game leg.
    criteria:
      - "A second, very different environment runs over the same core: a page showing a text and its output only"
```
