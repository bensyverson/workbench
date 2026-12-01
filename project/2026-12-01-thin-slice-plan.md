# A thin end-to-end slice: ask in an artifact, get a running workbench

*2026-12-01, session 30. The plan for `unnhEa`. Follows Ben's 2026-11-30 choice to park the default environment and target this ([backlog](backlog.md), "the default environment as a workbench Program").*

## What the person does

Opens one Claude artifact. A workbench is already running: [`examples/survey`](../examples/survey) (`site`, `rover`, `tally` and the `diagnostics` tool; none is a founding example). They type a request ("put the samples in a ring and make the rover faster"), press Ask, and watch the running workbench change. They can edit the text by hand, Apply, and undo, as on the kit page today.

## What runs where

> **Corrected 2026-12-01, same session, after Ben asked whether the agent gets `eval` as the originals do.** The single `apply({ text })` tool below is wrong. It contradicts a standing ruling: the in-page agent gets **one `eval` tool over `wb`**, with auto, ask and read-only modes gating `send` ([the lab API and CLI draft](2026-11-29-lab-api-and-cli-draft.md), section 6, ruled by Ben 2026-11-29; the founding proposal §11.4 says the same). The plan was written without checking it. `apply` becomes one function inside that eval scope, beside reading the text and the diagnostics and playing the workbench to see what it does. The blind legs tried `apply`, so the `eval` prompt needs its own legs. The platform probe stands.

Everything runs in the page. Chat-Claude only publishes the artifact: the kit's modules as sibling files, the packages beside them.

- The page calls `sample` with one prompt and one tool, `apply({ text })`.
- `apply` hands the text to kit/core's `apply`. A text that does not build changes nothing, and the tool returns its diagnostics, so the model corrects and calls again. A text that builds replaces the one in force, as one undo step, and the tool returns what is then listed.
- The prompt holds the instructions, the workbench language's guide, each loaded package (its generated reference and its Dialect, Grammar, Runtime and UI sources, or its tool source), the text in force, the diagnostics in force and the request. `sample` is memoryless and takes at most 256 KiB.

The package sources are in the prompt because `packageReference` (kit/package) prints seams only, not a Grammar's constructs. If the blind legs read them badly, the fix is a generated construct reference.

## Rules for this slice

- The agent writes the workbench file only: its parts' Programs, wires, params and layout. It writes no package.
- The packages are the page's. A person does not choose them yet.
- No book, no saving across a reload, no API-key path, no `file://` bundle.
- The prompt builder and the tool are a library with no DOM and no `claude` object, tested under `node:test`. The page wires them to `sample`.

## Probes, before building

> **Note 2026-12-01 (leaf `TRGPN9`):** probe 1's `scripts/slice-probe/`, named in the tasks below, is removed now that [it is answered](2026-12-01-slice-platform-findings.md); [scripts/slice-artifact](../scripts/slice-artifact/README.md) builds the artifact.

1. **Platform.** Does the kit page load as sibling files of an artifact, and run survey? Does `sample` run a page tool there? What are `sample.limits()`? [M0](2026-11-23-m0-platform-probe.md) showed each piece alone; nothing has loaded 243 modules (2.5 MB; the import graph of `kit/page/host/main.js`, `kit/define/index.js`, `kit/workbench/index.js`). The Artifact tool takes 255 files a call, so the packages go in a second publish. **If it fails to load:** a build step that bundles the kit, which needs its own decision.
2. **The prompt, blind.** The dogfood the local ruling requires: fresh agents (Sonnet and at least one Haiku) get exactly the page's prompt with a request and no other file; their text is checked with `wb check`. Requests cover a param change, a layout change, new samples, and a wire. How many take a second try, and what they guessed, changes the prompt before the page is built.

## Order

Probe 1 and probe 2 in parallel, then the build, then Ben's try on the published artifact. Probe 1 needs a person to open the page; probe 2 does not.

## Decided without Ben

| Call | Passed over | When that would be right |
|---|---|---|
| No book (as proposed on 2026-11-30; he answered the parking, not this) | a book page beside the run | if the slice is meant to teach the language |
| Packages fixed to survey's | the person picks, or uploads, packages | once the loop works for one set |
| The agent writes the whole workbench file | a patch tool (old and new text) | if files grow past a few hundred lines |
| Sibling files, no bundle | a bundled single file | if probe 1 fails, or for the downloaded form |

*Imported into `job` under `unnhEa` on 2026-12-01 (`N9Fk9n`, `rVMDCj`, `TRGPN9`, `DbO0ak`); the tracker is now the plan.*

```yaml
tasks:
  - title: Probe the platform with the kit page as artifact sibling files
    ref: platform
    desc: |
      Why: the thin slice runs the whole kit page inside a Claude artifact, which nothing has tried.

      What: a script in scripts/slice-probe/ that lays out a publishable folder (an entry page, the kit's imported modules, examples/survey and its packages), and an entry page that reports to the artifact's db what happened: whether the run started, its diagnostics, sample.limits(), and on a button press whether sample ran a page tool. kit/page/host's start takes the URL query as an option rather than only location.search. Plan: project/2026-12-01-thin-slice-plan.md.

      Out of scope: the request box and the prompt.
    criteria:
      - The folder served by scripts/serve runs survey from the entry page with no error diagnostics
      - Ben opens the published artifact and the results read from its db say survey runs and sample called a tool, or say what failed, recorded in a dated findings doc
  - title: Dogfood the in-page prompt with blind agents
    ref: prompt
    desc: |
      Why: the project's ruling is to dogfood what an agent is handed before freezing it. The in-page agent gets one memoryless prompt and one tool.

      What: scripts/slice-trial/ builds the prompt for examples/survey from the real files (instructions, the workbench guide, each package's packageReference and its Dialect and Grammar sources, the text in force, the request) and checks a returned workbench file with wb check. Blind legs (Sonnet and at least one Haiku) get the prompt alone. Findings in a dated doc, with what the prompt should change. Plan: project/2026-12-01-thin-slice-plan.md.
    criteria:
      - The prompt is built by a command, with its size in bytes printed, under 256 KiB
      - A dated findings doc records each leg's result, tries and guesses, and the changes made to the prompt
  - title: Build the ask box and the apply tool
    ref: build
    blockedBy: [platform, prompt]
    desc: |
      Why: this closes the loop the slice exists to show.

      What: a library (no DOM, no claude object) that builds the prompt from a loaded workbench and offers apply({ text }) over kit/core's apply, returning diagnostics; the page shows a request box and Stop only where claude.use("sample") resolves, shows progress, and handles each sample error code. A text that does not build changes nothing. Plan: project/2026-12-01-thin-slice-plan.md.
    criteria:
      - Tests drive the tool with a text that builds and one that does not, and see the history and the run as described
      - The page without sample shows no request box
      - The code is independently reviewed
  - title: Publish the slice and have Ben try it
    ref: try
    blockedBy: [build]
    desc: |
      Why: the slice's definition of done is a person asking in a real artifact.

      What: publish, Ben asks for two or three changes, edits by hand and undoes. Findings doc.
    criteria:
      - Ben's requests, what ran and what failed are recorded in a dated findings doc
```
