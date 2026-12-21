# Package origin and notices, ported to the Rust kit (2026-12-21, leaf uU1Bpx)

**The answer:** the rules exist and Ben ruled them ([2026-12-01](2026-12-01-packages-extend-vendor-fork-license.md), [2026-12-03](2026-12-03-package-edits-origin-reload-draft.md)). The code was built and reviewed in JavaScript (`5e6e0320`, `0584fefc`) and went with the JS kit; Rust kept only the manifest's `origin` shape. This is a port, plus what `wb bundle` does with it.

> **Correction to the leaf.** It recommends that `wb bundle` *refuse* strong copyleft and unlicensed packages unless the author acknowledges them. That conflicts with the 2026-12-01 ruling: the kit lists licenses and flags terms, and "the author chooses". A refusal would also be wrong whenever the author's own workbench is under the GPL, which the kit cannot know. **Decided: warn, never refuse.** If Ben wants a refusal, it is one severity change on the codes below.

## What to build

| Part | Behavior |
|---|---|
| `wb-package` | `origin` changes, notices and flagged terms as pure functions over `Files`, from `kit/package/{origin,notices}.js` at `d974d03d^`, with their tests |
| `wb package add <from> <to> [--source <text>]` | the retired `vendor.js`: copies a package folder unchanged and appends its `origin` entry. It fetches nothing; `--source` is the author's word for where it came from |
| `wb package mine <dir>` | the retired `--mine`: drops the last `origin` entry |
| `wb package notices <entry.bench or package folder> [--json]` | the report |
| `wb bundle` | the page carries the same report as inert text when any package outside the kit has a license or an origin; warnings go to stderr |
| Warnings | a package from elsewhere with no license; a declared license with no text; terms that bear on the use (share-alike, noncommercial, no derivatives), by identifier |
| Guide | what an agent needs: add a package with the verb, keep `LICENSE` and `origin` when editing, run `wb package hash` once after editing |

## Kept from the first version

- Editing is not forking: "modified" is derived by comparing hashes with the last origin entry, and reverting clears it.
- A report is whole or absent, never shorter: a package that cannot be read stops it.
- License text and file names cannot forge or reorder a line of the report, nor (new here) close the element that holds it in the page.
- `source` never defaults to a path, so nothing about the author's machine travels.

## The hash friction (26 times in one leg)

A package on disk already only warns when its hashes are stale (K006). The one change: a package edited many times in a check loop gets **one** warning line naming the command, not one per file. Automatic rehashing by `wb check` was passed over: a read verb must not write.

## Done when

The table is built and reviewed twice (a license report that is wrong is silently wrong), and a blind Sonnet leg adds an MIT package, edits it and bundles, with a correct notice in its page.
