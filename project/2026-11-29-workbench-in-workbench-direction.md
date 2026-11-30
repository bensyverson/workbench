# The workbench written in the workbench: a direction

> **Ruled 2026-11-29, session 15 (Ben): the fork goes ahead.** "Okay, let's go ahead on it." The grounds are his own, quoted in [the direction note](2026-11-29-workbench-in-workbench-direction.md), and [the design probe](2026-11-29-workbench-design-probe-findings.md) bore them out. The plan is [the workbench language plan](2026-11-29-workbench-language-plan.md). Questions 2 and 3 at the end were ruled in session 25 (2026-11-30).

*2026-11-29, session 14. A discussion note, not a plan and not a ruling. It records what Ben said after [the workbench trial](2026-11-29-workbench-trial-findings.md) found no difference in ease between today's glue and the one-file workbench Program, and the integrator's reading of what it would take. Nothing here is built or filed. The integrator's judgments are marked as such; none was measured.*

## What Ben said

On why to go ahead with a workbench Dialect although the trial did not favor it on ease:

> The real reason to go with a workbench Dialect is the ability for us to iterate the Dialect itself and create a Workbench for Workbench, essentially dogfooding the DSL concept. It may suggest ways we need to make Grammar or Dialect stronger. It may open the door to recombinations so that the workbench itself can be extended.

And on where that leads:

> So we did talk about extending DSLs at one point. The thought was: extensions can only extend, not restrict a language. But the bigger opportunity here would be if the Workbench core functionality and runtime was provided by a headless library, and the Workbench UI environment was defined entirely within Workbench DSL. That way you could create vastly different Workbench UIs with the same core functionality, and even bring in other DSLs and compose them the same way you'd compose any other DSLs in Workbench. I know it's "out there," but it does bring the Workbench into a more serious app-design territory that may be necessary for it to survive.

Earlier the same day, parking nesting: "one potential way this will go is pretty meta: creating a workbench for different workbench designs."

**The integrator's reading, not confirmed by Ben:** the fork (the spike's question 3) goes ahead, on these grounds and not on ease. The trial's recommendation to park it was made against the bar the ruling set (ease for a small model) and is superseded if he confirms.

## What it means, concretely

Three claims of rising reach. The integrator's view of each:

1. **The workbench level is a Dialect, so the kit eats its own Definition API.** Supported by evidence: [the spike](2026-11-29-workbench-as-a-dialect-spike.md) was a small version of this and surfaced ten things the API could not say, five of which help every Dialect (a whole-Program check that names a call, an exclusive bound, a data-only Dialect, a diagnostic for a self-referencing shape, call sites that survive a wrapper). And "a Program as an argument value" is not a concept for one client: every combination sketch ([the sketches](2026-11-27-workbench-sketches.md): the Virtual Camera, the Sequencer, Page Layout) describes a language that holds another language's Programs, and the backlog's "data across packages" is parked on the same wall.
2. **The workbench language can be extended.** Least proven. [The 2026-11-23 note](2026-11-23-dialect-composition-and-extension.md) reasons about extension with the rule Ben recalls (an extension only adds, so two extensions' union is defined unless names collide); it rules nothing and nothing is built. A new workbench verb also needs the host to learn its meaning, which no mechanism gives today.
3. **A headless core, and the environment itself composed in the workbench language.** The tools a workbench page has today (the editor, diagnostics, controls, params, readouts, traces, state, the transport and status line) become packages with views, composed and laid out by a workbench Program like any other part. The default environment is then one such Program, shipped with the kit, that a person can copy and change; a very different environment is another Program over the same core.

## What is already pointing this way

- **Views are the web** (the view contract): a view is a web element or a pure render function, and the layout that places views is in the glue. The eight generated views are already placed by name in that layout; they are the host's only because the host draws them.
- **This session moved two host decisions into the composed record** (the clock source, each view's Controls), and made the render check ask the host's judges as pure functions. Each is the host deciding less and a library answering more.
- **`kit/` already runs in the page with no Node built-ins**, and `kit/page` is a library under the thin `kit/page/host`. The host is about 4,300 lines (`wc -l kit/page/host/*.js`); how much of that is decision and how much is wiring has not been counted.

  > **Corrected 2026-11-29, session 15:** that command gives 3,857; with `index.html` and `host.css` it is 4,056. How much is decision is now counted: [the host inventory](2026-11-29-host-inventory.md).

## What it would take, and the hard questions

- **The run seen from inside.** A diagnostics panel or an editor as a part needs the run's own facts as seams: the diagnostics, the Program's text and its sites, the log, the status; and it needs to act on the run: pause, scrub, write back an edit. Today only `page.out.<control>` exists. This is a reflective part, and it is the core of the design.
- **Tools sit outside workbench time.** An editor's text or a scrubber's position cannot be state the run rewinds: scrubbing would undo the edit that caused it. The `page` part is the precedent (never stepped, never hashed). Tool parts need that status as a declared kind, not a special case per tool.
- **A broken environment must not lock its author out.** If the editor is placed by the Program it edits, a Program that does not build takes the editor with it. The core needs a floor: a minimal shell that always loads and can show the text and its diagnostics.
- **"Defined entirely in the workbench DSL" needs one reading.** The integrator's: which tools exist, how they are wired, laid out and themed is the Program's; each tool's own pixels stay a web view in a package, per [the M4 UI decision](2026-11-25-m4-ui-decision.md) and the view contract. It is not a new language for widgets. If Ben means the second, that reopens that decision.
- **The simple case stays simple.** An agent composing three packages must not also have to compose an environment: the default one is implied unless the Program says otherwise.
- **Nesting.** A workbench for workbench designs that plays the design live is a host inside a host, which un-parks [nesting](backlog.md). Editing a design as text and diagram, played in its own page, does not.

## A staging, if it goes ahead

> **Changed 2026-11-29, session 15:** stage 1 gains a recursive data shape, and stage 2's design covers a reference to a member of a declared thing ([the probe's findings](2026-11-29-workbench-design-probe-findings.md)). The staging as planned and filed is in [the plan](2026-11-29-workbench-language-plan.md).

Each stage stands alone. The integrator's proposal:

1. The five general Definition API gaps the spike found.
2. Programs and handles as argument values, and several Programs in one file, dogfooded blind with two clients: the workbench, and one combination sketch (the Sequencer importing the synth, or Page Layout importing a font), so the capability is not shaped by the workbench alone.
3. The workbench Dialect in the kit, kit/compose's analysis as its elaboration, `compose()` retired (ruled), after the view-is-the-web deletion.
4. **An inventory of what `kit/page/host` decides** that is in neither the composed record nor a package: the cheap first step toward the headless core, in the manner of [the view inventory](2026-11-29-view-inventory.md). It can run now, beside stage 1.
5. One tool moved out as a package (the diagnostics view is the smallest that needs the run seen from inside), then the default environment as a workbench Program.

## Open with Ben

1. ~~Is the fork ruled: go ahead, on these grounds?~~ **Ruled 2026-11-29, session 15: yes.** "Okay, let's go ahead on it."
2. ~~Does "defined entirely in the workbench DSL" mean composition, wiring and layout of tools whose pixels are web views (the reading above), or a language for the tools' own interface?~~ **Ruled 2026-11-30: arrangement first, the door left open** (below).
3. ~~In a workbench for workbench designs, does the design play live inside the page?~~ **Ruled 2026-11-30: no; preview switches the page** (below).

> **2026-11-30, session 24.** Ben asked the integrator's view: "Should we make it necessary for a workbbench client to be dynamically reprogrammable? OR is it enough for the client to allow workbenches to be designed?" Answered, **awaiting Ben's ruling**:
>
> - **Question 3:** neither live nesting nor design alone. A client lets a workbench be designed and previews the design by switching the whole page to it, with a way back through the minimal shell stage 5 needs anyway. Live play beside the editor needs nesting, which stays parked; new core code should not assume it owns the document, so it stays possible. Passed over: design only (a slow loop, awkward in one artifact), and live nesting (when watching the design change while editing it matters).
> - **Question 2:** a tool's own interface is not written in the workbench language. The Program chooses, wires, lays out and themes tools; each draws itself as web code in a package. Passed over: a language for tool interfaces (when pieces inside a tool must be recombined).
>
> **Ruled 2026-11-30, session 25 (Ben).** On question 3: "Yes, great recommendation". On question 2: "Arranging whole tools works. The other option is a layout and interaction DSL (HStacks, VStacks, etc). [...] The best path might be to arrangement first, but in a way that leaves the door open to full specification, which would clearly be preferable (as long as there are prebuilt components we can leverage or start from, so each workbench doesn't have to reinvent the wheel)." Ben also asked for `.pen` (`../woodcase/`) to be looked at as a candidate for that language.
