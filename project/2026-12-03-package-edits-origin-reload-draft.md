# Draft: editing packages, where they came from, and code reload on the timeline

*2026-12-03, session 38, leaf `iaw7uQ`. Ben ruled the origin rules below; the rest is a draft with a recommendation for each open point. It replaces "Fork" in [extend, vendor, fork and license](2026-12-01-packages-extend-vendor-fork-license.md) where they differ: **editing a package is not forking it.***

## Ruled (Ben, 2026-12-03)

- A person may generate packages, have an agent glue them, then keep changing them. None of that is a fork. Serial edits never stack into a chain.
- **Origin is recorded when a package arrives from elsewhere**: source, name, version, file hashes. A package created here has none, and its edits are just edits.
- **"Modified" is derived** by comparing hashes with the origin, never counted. Reverting makes the package unmodified again.
- A new origin entry only when a package passes through someone else's hands, never per edit.
- Edit history belongs to the timeline or git, not the manifest.
- The kit records what it saw and cannot prove authorship. A person may mark a package as theirs, and it is no more than that.

## Origin

A manifest field, written by the kit's tools and not by authors:

```json
"origin": [ { "source": "<where it was taken from>", "name": "<name>", "version": "<version>", "license": "<SPDX or null>", "files": { "<path>": "sha256-<base64>" } } ]
```

- A list, oldest first: one entry for each pair of hands.
- **Arrival** (`scripts/pkg/vendor.js <from> <to>`, and later the page's import) copies the package unchanged and appends an entry. It appends nothing when the package already matches its last entry.
- **Modified:** `name`, `version`, `license` or `files` differ from the last entry. `entry` and the other manifest fields are not compared: a change to what they name changes `files` in any case that changes behavior, and comparing whole manifests would need a canonical form, since `origin` is inside it.
- **Mine** (`vendor.js --mine <dir>`): removes the last entry only, so what earlier hands recorded stays.
- **Notices** (`scripts/pkg/notices.js <workbench>`): for each package its name, version, license, origin entries and whether it is modified; the license texts; a warning for a package with no license that has an origin (all rights reserved, someone else's). Terms that bear on the use (share-alike, noncommercial, no derivatives) are named by SPDX identifier. The kit computes no license for the workbench.

> **Built 2026-12-03 (stage 1, leaf `iaw7uQ`)**, as above; [kit/package](../kit/package/README.md#origin-and-notices) and [scripts/pkg](../scripts/pkg/README.md) are the record. Decided while building: arrival refuses a package whose manifest does not describe its files (stale hashes among them; the other option, recording the bytes that arrived beside a manifest that disagrees, would show as modified or not depending on a later rehash) but takes one this kit cannot load for another reason (K003, K007); `source` defaults to the folder's own name, never a path; the report derives "modified" from the files as they are, not from the manifest's hashes, and flags terms of every origin entry's license too; `--mine` run again removes another entry.

## Editing package files in the page

The Editor's file picker becomes editable.

- **Apply builds a new version of the package in memory.** The kit writes the manifest's hashes itself, so nobody rehashes by hand. It loads and checks the version as it loads any package; a version that does not load is refused and the draft is kept.
- **One history.** A step holds the Program's text and each package's version, so Undo, Redo and a scrub move them together: the page shows what was true then.
- **Nothing is written to disk.** The edited files leave the page by download (the same bundle an upload reads).
- **The in-page agent does not edit package files** in these stages. A package's code runs in the page, so that is a larger permission than editing the workbench file, and it is **Ben's call** (below).

> **Built 2026-12-03 (stage 2, leaf `twwNv3`)**, as above; [kit/core](../kit/core/README.md#package-files-package-filesjs) and [the page](../kit/page/host/README.md) (Package files) are the record. Decided while building: the manifest is read only, and only the edited file is rehashed; the versions in force are what the page opens afterward (presets, a failed test, a new workbench file) until the package is given again; test results are dropped by a version change; Undo and Redo no longer put the Program's text over an unapplied draft; a custom element's module, and what it imports, keeps its URL when an edit does not reach it, because a page defines a custom element once (corrected 2026-12-03, leaf `Eemyxh`: at first every unreached module kept its URL, which let module-level state survive a data edit), and a changed element module is accepted with an H015 warning (passed over: refusing it, which would leave the edit with no way out of the page).

## Code reload without restarting the timeline

Today any new package code starts a new run. A `rebuild` input can already carry a new package content key, but the run keeps the runtime and data files it started with (kit/run, leaf `FtbfNP`).

| Option | For | Against |
|---|---|---|
| A. New run (today) | nothing to build | the whole timeline goes, parts of other packages with it |
| **B. Restart the edited package's parts at that stamp (recommended)** | the rule a build-time param already follows: revision bumps, `init` again, Event queues kept, state Controls redelivered; other parts keep their state | the run must take new runtimes, Kernels and files mid-log; a replay needs every version |
| C. Keep a part's state when the new code accepts it | a simulation continues under a new `step` | an edit to `init` silently does nothing; state that passes the check may mean something else |

**B.** The log's `rebuild` input names the version by content key; the host holds each version's files and loads them all before a replay, as `replayBuild` does for texts. A version whose ports no longer fit the wires, or whose clock the composition cannot take, is a structural edit: a new run, said so.

**A view-only edit restarts nothing.** When only files the run never imports changed (a view's `render` or `panel` file, a custom element's module), the page swaps the view and the part keeps its state. The UI module itself declares Controls, so an edit of it restarts.

> **Built 2026-12-07 (stage 3, leaf `9fvyzh`)**, as option B: [wb-run's README](../crates/wb-run/README.md#rebuilds-the-timeline-and-display-frames-of-a-composition-leaf-3lr1aW) (A package edit reloads in place) and [wb-core's](../crates/wb-core/README.md) (`LiveBench::retext_files`) are the record. Decided while building: a rebuild input names a version of the files in its `name`, and the host holds each version; a part's build key covers only its package's files (and what they `use`), so an edit of another package gives it the same key; a state-keeping edit follows the single Program's rule (Ben, 2026-12-07, `TLXWIk`: a tick or frame Program keeps its state when its type is unchanged, a demand Program re-inits), which replaces this draft's "restart" for clocked parts; a package's `ui` blocks are left out of the key, so a view edit restarts nothing, but one that changes the Controls the page shows is a new run (the form is drawn once). Passed over: a "keep state" button (option C).

## Stages

1. **Origin, vendor and notices.** No page change. This is leaf `iaw7uQ`.
2. **Editable package files**, applied as a new run (option A) with the timeline saying it restarted. Useful on its own, and it settles the history and the refusals.
3. **Reload in place** (option B), then view-only swaps.

## Serves

Grotesk (a non-game: change the outline code and see the face), Lens Bench (a data file edit: the glass catalog) and the sequencer (a view-only edit while the clock runs).

## For Ben

| Question | Recommendation | Pick the other when |
|---|---|---|
| May the in-page agent edit package files? | not yet; a person only | the agent is the main way people change a workbench: then behind a per-package yes |
| Does a code edit restart the part, or keep its state? | restart (B) | live tuning of a long simulation matters more than predictability: then C as a per-edit "keep state" button |

> **Ruled (Ben, 2026-12-03, session 39):** agent edits to package files can wait. The in-page agent keeps writing the workbench file only.

> **Fixed after stage 2 (2026-12-03, session 39; leaves `lQobIq`, `HCAKiu`, `mlVMDJ`, `Zi0KLB`, `TCd6Qs`, `JB2icv`)**, as [kit/core](../kit/core/README.md#package-files-package-filesjs) and [the page](../kit/page/host/README.md) record. Decisions:
>
> | Question | Decided | Passed over, and when to pick it |
> |---|---|---|
> | An element module that reaches the grammar, UI or runtime leaked registrations between versions | refused, K022; the Dialect may be imported, since it registers nothing | registering again whenever a version is put in force: if a real element needs its grammar |
> | A second open defined custom elements again | one URL for each element module text per loader; a changed one is said, with the fix to load the page afresh | renaming tags per version: if elements must be edited live |
> | Edits that only build together | several drafts applied as one step (`applyDrafts`), offered once two drafts exist | accepting a version while the Program stays unbuilt: ruled out, since the page would hold a state it cannot run or undo into |
> | Another open dropped drafts silently, so the "try again" advice could not be followed | the editor sets drafts aside and gives each back wherever its file reads as it last did | advice to copy the draft first: a race the person cannot win |
> | A manifest that is not JSON | lists the files a package could hold, read only | an editable manifest: when hand-mending a manifest in the page is wanted |

```yaml
tasks:
  - title: Edit package files in the page, applied as a new run
    ref: editfiles
    desc: "Why: stage 2 of project/2026-12-03-package-edits-origin-reload-draft.md."
    criteria:
      - Apply of an edited file loads a new version with hashes written by the kit, or refuses and keeps the draft
      - Undo and a scrub within a run move Program and package versions together
      - Edited files can be downloaded
  - title: Reload package code in place on the timeline
    ref: reload
    blockedBy: [editfiles]
    desc: "Why: stage 3 of project/2026-12-03-package-edits-origin-reload-draft.md (option B; view-only edits restart nothing)."
    criteria:
      - A code or data edit restarts only that package's parts and the timeline keeps its past
      - A replay of a log with code edits matches
      - A view-only edit keeps state
```
