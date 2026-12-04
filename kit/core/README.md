# kit/core: what a workbench keeps, running or not

The **Core** of [the core design](../../project/2026-11-30-core-design.md): the loader, the text and its history (which holds each package's version too), the test results, the diagnostics and the run, held whether or not anything runs. No DOM, no Node built-ins, and it owns no document, so a page may hold two, and a test, a teaching page with no editor or `kit/wb` uses the same modules. Its first user is [the workbench page](../page/host/README.md). [kit/agent](../agent/README.md) is the in-page agent's tool over one. Not built: the design's tools, selection, tool state, shell floor and preview. Tests: `test/`, and the loader's and the editor's in `../page/host/test/`.

## The Core (`core.js`)

```
createCore({ env, requestFrame, createSession })
```

`env` is the loader's `LoadEnv` (`urls`, `makeUrl`, `importUrl`, `renderCheck`), `requestFrame` the frame source, and `createSession(loaded, options)` makes a run (`RunOptions` and `CoreRun` in `types.d.ts`, whose `install` calls `committed` as it takes a text, and whose `onText(load)` says the run moved along its timeline to the text of an earlier `install`, or its first, whose `onCommit(commit)` answers the write's end, and whose `onScrub()` comes before a scrub or a seek moves anything; kit/page/host's `createSession` is one). The run and the render check are handed in because they live in kit/page/host, which imports this folder.

| | |
|---|---|
| `.add({ packages?, glue? })` | adds packages (by label) and the workbench file to what `open` opens; they stay over later opens |
| `.open()` | the workbench file on those packages, or the packages alone |
| `.openPreset(package, example)` | one package's example, run alone |
| `.openTest(package, result, at)` | a failed test's example with the test's log as the run's inputs, paused at `at`; the test results stay |
| `.runTests(progress?)`, `.cancelTests()`, `.tests` | the package tests: `{ running, progress, packages }`; `progress()` is called as it changes |
| `.apply(draft, from?, may?)`, `.write(commit)`, `.undo(from?, may?)`, `.redo()` | the editor's writes (`editor.js`); a refusal is listed under `editor`. Each answers `{ ok: true, text, changed, step, prior }`: the history step in force after it and the one before it, equal when nothing changed. `from`: apply's is the text the draft was made from, undo's the `step` to undo; when another is in force by its turn the answer is `stale` and nothing is listed. `may`: asked once the text is built, before it is put in force; false is `stale` too. A write the timeline dropped (below) is `stale` with `cause: "timeline"` and is listed |
| `.hasStep(step)` | whether a history step can still be reached by undo or redo, or is in force |
| `.status` | `empty`, `loading`, `unbuilt`, `unrunnable` or `running` |
| `.opened`, `.loaded`, `.run`, `.frame`, `.text`, `.canUndo`, `.canRedo` | the count of workbenches opened; the load in force; the run; its last frame's snapshot; the text and its history |
| `.applyDrafts({ program?, files? })` | the Program's new text and package files' (`{ label, path, draft }`), put in force together as one history step (below). Answers as `apply` does |
| `.applyFile(label, path, draft)` | `applyDrafts` of one package file |
| `.packageBundle(label)` | the package, in the version in force, as `{ name, type, bytes }`: the bundle file an upload reads; null for a label that is not loaded |
| `.timelineMoves` | how many times the timeline has moved under the writes: a writer that builds before it asks compares it, and drops its own write when it differs |
| `.packageFiles()`, `.readPackageFile(label, path)` | the source files of what is loaded, in the versions in force, below |
| `.diagnostics()`, `.report(listed)`, `.listed(source, ds)`, `.problem(message)`, `.refused(ds)` | the one list, and what appends to its `host` slot |
| `.subscribe(listener)` | `listener(change)` with `status`, `diagnostics`, `text`, `frame` or `selection`; returns the unsubscribe |

### Invariants

- **Lifetimes.** Loaded packages, the text, its history and the test results live until another workbench is opened (a new version of a package drops the test results). The run lives until the next text it cannot take as an edit, or the next change of a package's version.
- **One history.** A step holds the Program's text and each package's version (its files and what was loaded of them; versions are never changed, so a step that is gone back to has exactly the bytes it had, and the modules). Undo and Redo move both. New package code always takes a new run, an undo's or a redo's too; a step that differs from the one in force only in its text goes in place as before. Within a run's timeline the versions are the same at every moment.
- **The timeline holds the text** ([the design](../../project/2026-12-02-timeline-holds-the-program-design.md), stage 1). A text put in force in place is an entry of the run's log. When the run moves to a moment with another text (a scrub, a seek, a step or a Resume; a session's `onText`), `text`, `loaded`, the `load` slot, `canUndo`, `canRedo` and `hasStep` are that moment's, told as `text`. So the undo steps at T are the edits at or before T, and an undo is an edit made there, which discards the later history like any other. A text the run cannot take in place starts a new run, which is a new timeline: the page says that the timeline restarted, and the undo steps come across.
- **A scrub drops the writes still waiting** ([the design](../../project/2026-12-02-timeline-holds-the-program-design.md), "Writes and a scrub"). A scrub or a seek (a session's `onScrub`), and a move to a moment with another text by any means, makes every write asked for before it and not yet in force keep nothing, one that crosses no text edit included, whatever it would have failed with. Each is `stale` with `cause: "timeline"` and listed under `editor` as an H012 warning that names what was dropped. A write asked for after the move is untouched. A release's `onCommit` answers its write, so the session knows its preview is unwritten until then and takes it out before it moves.
- **Nothing replaced is heard.** A replaced run's commits, frames, problems and refusals, an edit still building, and tests still running when another workbench is opened reach nothing. Of two loads in flight, the one asked last wins. A host needs no guard of its own for these.
- One exception, within a workbench: a release made while its run was still the one in front, and waiting its turn behind an Apply that then starts a new run, is written onto the text that Apply leaves.
- **One commit point.** A write, an undo or a redo either succeeds, with the text, the history, `loaded`, the `load` slot and the run describing the same thing (`ok: true` means the text and the packages' versions are in force), or is refused with nothing moved and the refusal listed. Everything that can fail comes first; then the run takes the text (all its records or none in place, kit/run's `rebuildNow`; the swap of runs when it cannot take them so) and, with no step between that can fail, the history moves and `loaded` follows. `text`, `canUndo` and `canRedo` are read from the history itself, which no write moves before then.
- A refusal: a package's new version does not load; the text does not build (on the packages of the step it is for); a newly written text's part could not start in a new run; `createSession` throws; anything throws before the commit point (`editor.js` answers a refusal, never rejects). A write whose workbench was replaced while it built is `stale`.
- In place is tried first. What the run refuses there (`rebuildNow` takes the records one at a time, each planned against the others' old ones, so two that only change together fail) goes to a new run, which judges the text whole: accepted with the new-run warning saying why, or refused with nothing moved.
- A new run refuses an apply or a write (`TEXT_FROM.WRITE`) for a part whose init throws, except a part already stopped by that in the run it replaces, with the same build (`CoreRun.unstarted`). An undo or a redo (`TEXT_FROM.HISTORY`) puts back any text that was in force before, one with a part stopped then included: it is accepted, the part stopped and listed. With no run to replace (`unrunnable`) the new run is made and that part is stopped and listed.
- A release that is refused also has its preview taken out of the run (`CoreRun.restore` of its part: a logged rebuild of the text). Another part's preview, a drag still under way, stays. A refused release of a param leaves the param set.
- What throws after the commit point leaves one state, the new text in force, and is a `host` problem: the earlier run's `stop`, the new run's `start` (it is in front all the same), a session's dropping of drags and telling of panels. A run's status that cannot be read leaves its slots as last read, said under `host`.
- A text that does not build keeps the run and the text it had. `unbuilt` is only for a workbench with no run: its text has errors, or it is packages alone.
- An open puts the new workbench in front, then makes its run, and does not reject. When `createSession` throws, the workbench is opened with no run (`unrunnable`) and why is a `host` problem; so is a throw as the run starts, or seeks to a failed test's instant. A part whose init throws is shown stopped and listed under `run`. A load that throws opens nothing.
- A listener's throw changes nothing of what the Core was doing: the others are told, and it is listed under `host`, once for each message (`listeners.js`).
- Each history step has an identity (`step`), which undo and redo go back to. Texts do not tell steps apart: the same text applied again after another is a new step.
- A run starts as it is opened. The run is stopped as the next load starts. A load that throws is a `host` problem and leaves the earlier workbench, its run stopped and `status` still `running`.
- `text` moves at the commit point, not while a text builds.
- The notices compare what the Core holds after each of its calls and each frame. `status` is told when the status, the run or the workbench differs; `text` when the workbench, the text, `canUndo`, `canRedo`, the count of texts put in force in place or a package's version differs; `frame` for every notice of the run's.

## What a tool is given

`facts(reads)` is the facts a tool reads, as plain frozen copies (`diagnostics`: the one list). `act({ name, view, acts }, action, data)` does one action and returns whether it was done; the only one is `reveal`, which sets `selection` (`{ file, line }`) and tells `"selection"`, every time it is asked. It holds the workbench file (or the preset's example) alone: another file, or a line past the text, is H019; an action the tool does not declare, or data of another shape, is H018. Both are listed once, under `tool`, by `listedOnce`. The selection is dropped when the text moves. Nothing of this is logged.

## The loader and the text

| | |
|---|---|
| `load.js` | packages, a workbench file, a preset, their diagnostics, `reloadText`, `replayBuild(loaded, log, env)` (the `build` a replay takes for a log that holds text edits: every text built first), `runLoadedTests`; `env.renderCheck` runs the render views and panels. `Loaded.given` is the package files the load was given, one that did not load included |
| `sources.js` | the URL query, a fetch, an upload, a bundle, and which package folders a workbench file needs (`importedPackages`: the names it imports or re-exports from, never a path or URL) |
| `workbench-file.js` | a workbench file's imports and handle tests |
| `text-file.js` | which file a module URL is: the text's, or a package's module. A diagnostic placed in neither (a stack that gave no place or, under WebKit, one that lost the file's own frame) is listed on the text with no line |
| `editor.js` | the editor's text, history, write-back and `revise` (a new version of the packages, with the same text or another), `rebuildWith`, `rebaseDraft` and `createDraft` |
| `core-texts.js` | a Core's workbench's editor, and the moments of the run's timeline it follows |
| `core-tests.js` | one run of the package tests at a time |
| `tool-acts.js` | a tool's `facts` and `act`, below |
| `listeners.js` | the Core's subscribers, one's throw kept from the others and from what is being done |

What they load and refuse is described in [the page's README](../page/host/README.md#loading).

## Package files (`package-files.js`)

The sources of what is loaded, to be read and edited; nothing is fetched or written to disk. `packageFiles(loaded)` is one `{ label, name, files }` for each package the load was given (`Loaded.given`), one that did not load included. A `.js` file that the manifest lists in `files` alone is a `library`. `files` are `{ path, role, bytes }`: every path the manifest's `files` lists, and the manifest, in the order of `FILE_ROLE` (`dialect`, `grammar`, `runtime`, `ui`, `tool`, `module` for the manifest's `modules`, `library`, `other`, `example`, `refusal`, `manifest`). A manifest that is not JSON lists every file given that a package could hold (a normalized relative path: what its download holds), so the fault can be found; all of them are read only, the fix being to download the package, mend its manifest and upload it again. Dotfiles are never listed. `readPackageFile(loaded, label, path)` is `{ state, bytes, text? }`: `text` (`FILE_STATE.TEXT`), `binary` (not UTF-8, or holding a NUL), `large` (over `MAX_SHOWN_BYTES`, 200,000) or `missing` (not listed, or listed and not given). An edit of the Program's text, a preset's example included, changes no package file, and an edit of the package's copy of that example does not change the Program.

**Editing** ([stage 2 of the design](../../project/2026-12-03-package-edits-origin-reload-draft.md); `test/package-edit.test.js`, `test/package-together.test.js`, `prerelease/package-edit.prerelease.js`). `.applyDrafts` on a Core calls `editPackages`: for each package with drafts, one new version (the files' new bytes, the manifest with their hashes written in it, every other value, `origin` among them, kept and no origin entry added), loaded and checked as any package is. All load or none is taken, and every one that does not is said. Then the Program's text, or its draft, is built on them all and, a package having changed, a new run starts, listed under `editor` as a `LOAD` warning that the timeline restarted. Rules:

- Only the label edited changes; two labels given the same files stay two packages.
- Read only: the manifest, binary, large and missing files, every file when no Program is open (packages alone), and every file of a package whose manifest is refused. `Core.readPackageFile` says why (`locked`).
- A draft that equals the file but for line endings changes nothing, and drafts that all do are no step. A file whose every line ends in CRLF keeps that; a byte order mark in the draft is kept. An edit that would leave the file over 200,000 bytes, or holding a NUL, is refused.
- One step, however many files: one Undo takes it back. A step from a state with no Program built (a package that did not load, a text that did not build) cannot be undone: there is nothing built to go back to. A Program that is refused alone, or a version that is refused alone, may be taken with the other; no version is taken while the Program stays unbuilt.
- Refused, with nothing moved: a version that does not load (its K diagnostics are listed under `editor`, each naming the package, file and line), a Program that does not build on it, a run that cannot be made, a part it can no longer start.
- A package that did not load can be fixed this way; its `package <label>` diagnostics go with the version that loads. Only the files edited are rehashed. The Program must build on the result, so two packages that both fail to load, or a change that packages and the Program only build with together, are drafted and applied together, and a refusal's fix says so (naming the packages that still do not load).
- A new version, an Undo's or a Redo's included, that would be put in force while another workbench is loading is refused (H012). No text is to blame (the diagnostic `blames` the moment), so it is listed as it is, with a fix a person can follow after that open (an Apply: again once it finishes, the editor having kept the draft; an Undo or Redo: again only if the open fails, since one that succeeds starts a new history), not wrapped in the writer's advice about its draft.
- A version put in force is what the Core opens afterward (`openPreset`, `openTest`, `open`), until the label is given again by `add`. Opening starts a new history.
- A new version's modules are new modules, so module-level state (a memo of a parsed data file) is not carried from the old files. The exception is a custom element's module and what it imports: a page defines an element once, so each of those whose text, imports included, this loader (a `LoadEnv`) has made before keeps its URL and is the same module, state included, for the runtime too if it imports it; that holds across versions, opens, presets and a package given again. An element's module may therefore not reach the package's grammar, UI or runtime module (kit/package's K022). An edit that gives an element's module a text it has not had is listed as an H015 warning, and the page keeps the first definition or shows the part's text (the page says the same of a module given again: [the page](../page/host/README.md#views)). Render and panel views take up their new files with the new run.
- Undo and Redo load nothing: they go back to a version's own modules, with whatever state those have gathered.
- The package tests' results are dropped by a change of version, a running run's too.
- The in-page agent has no way to this: `wb` (kit/agent) writes the Program only. A declared action still running when a version changes writes nothing.

`packageBundle(loaded, label)` is the package as kit/package's bundle (`<label>.bundle.json`), dotfiles left out, files that are UTF-8 as text. Unapplied drafts are not in it.

## Diagnostics (`diagnostics.js`, types in `types.d.ts`)

| | |
|---|---|
| `listedDiagnostic(source, d)` | any of the kit's diagnostics as a `ListedDiagnostic`: `source`, `code`, `severity`, `message`, `fix?`, `file?`, `line?` (from `loc` or `line`), `text` (`d.text`, or the code, the message and the fix) |
| `createDiagnostics()` | one list, its own slots and subscribers |
| `.report(list)` | appends to the `host` slot |
| `.replace(slot, list)` | replaces one of the other slots |
| `.list()` | a new array: the slots one after another, in `SLOTS`' order |
| `.subscribe(listener)` | `listener(list)` is told by `notify`; returns the unsubscribe |
| `.notify()` | tells every subscriber if the list differs from the one last told |
| `runDiagnostics(status)` | a run status (`page.status()`) as `{ halted, page, run }`; `undefined` empties all three |
| `testDiagnostics(packages)` | the package tests' results as the `tests` slot |

The slots, in order:

| Slot | Is | Written by the Core |
|---|---|---|
| `host` | problems the host or a tool reported, refusals included | appended to, never emptied |
| `tests` | the package tests' | by each test run; emptied by another workbench |
| `load` | what loading the packages found, then the text's: its build's, composition's and render check's | by each load, and each text put in force |
| `halted` | why the frame loop stopped | each look at the run |
| `page` | the page's | each look |
| `run` | the run's (a rewind shortens it) | each look |

- Writing a slot tells nobody. A writer writes all it has, then calls `notify` once, so a subscriber never sees half of a change.
- The first `notify` always tells, an empty list included. After that "differs" means the entries' `text`, in order: a change of only a severity, a source or a line is not told. The Core gives that first notice before anyone subscribes, so a host draws an empty list itself.
- A slot holds the entries it was given when it was written. A source whose own list changes later is listed again only after another `replace`.
- A slot is not a `source`. A refused edit is a `run` entry kept in the `host` slot, and a halt is a `page` entry in the `halted` slot.
- Nothing here groups, sorts or removes duplicates: that is the viewer's. A halt is listed twice, as `halted` and as the page's own H004.

**The `load` slot describes the text and the package versions in force**, as `loaded` does (its `source`, `composed` and the rest are theirs). Each text put in force (an Apply, a write-back, an undo or redo; in place or as a new run) lists everything its own build found, lines included, in place of the earlier text's. Only `Loaded.packageDiagnostics`, which no text produced, carries over, and a package's new version replaces its own (`core.js`). A refused text changes nothing of the slot. The build reads the text's declared values, not the run's set params.

## Diagnostic codes

None of its own: it lists other modules' (`load.js`'s `LOAD`; `editor.js`'s H011 and H012, `package-files.js`'s H012 for a refused edit and H015 for a changed element module, are the page's).

## Traps

- **Two `blobEnv()`s in one test share modules, or a failing URL assert prints megabytes** → each env counts its URLs from 1 (salt one's `makeUrl`); compare module URLs with `assert.ok(a === b)`. (confirmed 2026-12-03)
