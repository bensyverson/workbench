# Packages can be extended, vendored or forked, and each declares a license

*2026-12-01, session 30. From Ben's questions about fragments, immutable packages and licensing.*

## Ruled (Ben, 2026-12-01)

- The kit is **MIT** licensed ([LICENSE](../LICENSE)).
- Extending packages is not needed for the thin slice, but should follow it soon. Fragments have worked well elsewhere; other methods are open.
- A package need not stay immutable: a person may fork it and edit it.
- The order below.

## The proposal Ben accepted the order of

A **package** is one Dialect, Grammar and Library with their runtime and UI (or a tool alone). It is the unit that is copied, hashed and licensed.

| Act | What changes | What it guarantees |
|---|---|---|
| Extend | the package is untouched; something is added to it | every program that was legal keeps its meaning |
| Vendor | an unchanged copy travels with the workbench | it matches the original byte for byte |
| Fork | an edited copy | nothing about the original; it records its name, version and hashes |

- **Extend or fork:** anything that can change what a legal program means is a fork (first proposed in [dialect composition](2026-11-23-dialect-composition-and-extension.md#extending)).
- **Vendor or fork** is decided by the manifest's file hashes, not declared.
- A fork's code runs in the page, so the in-page agent editing one is a larger permission than editing the workbench file.
- **License:** a manifest `license` field (an SPDX expression) plus the license text among the hashed files. A missing license means all rights reserved.
- **The kit does not compute a workbench's license.** It lists each package's license and whether it was modified, writes a notices file and flags terms that bear on the use (no derivatives, noncommercial, share-alike). The author chooses.

## Order

1. License the kit (done).
2. The manifest `license` field.
3. Finish [the thin slice](2026-12-01-thin-slice-plan.md).
4. Extension: which layers it may reach (Library and Grammar first), two or three shapes tried by blind agents before one is picked.
5. Fork, with the notices report.

## Left open

- The extension mechanism itself.
- What blocks or warns on publication for a package with no license, and what the published artifact carries.

```yaml
tasks:
  - title: Extend, vendor, fork and license packages
    ref: root
    desc: "Why: Ben (2026-12-01) wants packages extensible soon after the thin slice, and forkable. project/2026-12-01-packages-extend-vendor-fork-license.md."
    children:
      - title: Add a license field to the package manifest
        ref: field
        desc: "Why: unknown manifest keys are errors, so the field is cheapest to add before others write packages."
        criteria:
          - A package declares an SPDX license and ships its text among the hashed files
          - The kit's example packages declare MIT
          - The change is reviewed
      - title: Design and try package extension
        ref: extension
        desc: "Why: a person composing a workbench cannot add to a package's component. Try two or three shapes on blind agents. Extension never changes what a legal program means."
        criteria:
          - Two or three shapes are tried by blind agents, including a non-game package, and one is recommended in a dated doc
      - title: Fork a package and report licenses
        ref: fork
        blockedBy: [extension]
        desc: "Why: some changes need the package edited. A fork records its original; the report lists licenses and modifications and writes notices."
        criteria:
          - Vendored and forked copies are told apart by hash
          - A notices report is produced and a missing license is flagged
```
