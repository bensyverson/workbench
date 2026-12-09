# Handoff: session 75 (2026-12-08)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**Chapter 2 is designed and planned; v1's book, gallery and guide landed.** The converge picked one design from the Fable and Opus takes, and Ben ruled the four taste questions ([converge](2026-12-08-chapter-2-converge.md), [plan](2026-12-08-chapter-2-plan.md), root `UMJPBs`). Then eight agents closed 14 v1 leaves: the Book pane, a Program picker, the trimmed gallery (published), the guide teaching the book, `wb bundle` printing the artifact declaration, `wb run` reading what a person sees, a click reporting where it happened, and package hashes as warnings. **Next: Ben's fit ruling, a wb 0.1.2 release (his yes), then the CDN loader and the page defects.**

## What landed (34c29576..HEAD)

| Commit | What |
|---|---|
| 8149f8eb | chapter 2 converge and plan (Ben: declared by use, `persist` fields, pixels first on the CPU, the C engine as a child process) |
| 0af4372d | the gallery trim in `job`: seven examples to the chapter 2 showcases container `04QvPj` |
| 2188163c | guide: `topics/book.md` (offer a book, Quick Start either way), the artifact declaration (`wb_bundle::declaration`, printed by `wb bundle`), `within=`, `shot`, `dash:`, frame arity |
| c9a42b10 | the gallery: five Bench entries, each its own artifact, an index at the gallery URL; release hardening (Rosetta, `main()`, COMMIT checks); the judge's partial records |
| 41a26ae2 | `wb run`: the shown tab only (`tab=`), paint-order hits with transforms, `hits: .none`; `wb check` lowers each GPU surface (R008, R003) |
| 2c59391f | the Book pane (links drive the bench; `Request::Book`, kind 28) and the Program picker |
| 108ef5b0 | a click's `send` fills the record's point field with the press point |
| acb95bec | review fix: undo of a book page asks no run |
| 0a020154 | headless hits: W015, `hits: .all` blocking, per-layer `at=`, per-shape group regions, cross-layer cover; the uniform-fit mechanism (off) |
| 3bf9bb0b | package hashes: an author's own package warns (K004/K005/K006 on the files list), `wb bundle` writes hashes |

**Published (private):** the gallery index https://claude.ai/artifact/Lu3sG2GkSNErB35zpQ1HZD (capabilities cleared); Lens Bench, Fields, FM synth, Playground republished at their slugs; the epidemic explorer, new, https://claude.ai/artifact/2toWAscAHGyzHNfJsD52iB (`downloads`, `sample` declared). Tag `js-gallery-final` pushed.

**Reviewed:** 41a26ae2 and c9a42b10 (rev75b), 2c59391f (rev75a). **Unreviewed:** 2188163c (guide, small code), 108ef5b0, 0a020154, the package-hash commit (about 1,100 production lines together): review them first next session. Also still unreviewed from session 74: 34f81537, `homebrew.sh`, the release workflow.

## For Ben

1. **The frame fit (`7vHb3g`). Ruled by Ben (2026-12-08): `frame <F>: <dims> in <unit>`; a frame whose axes share a unit fits uniformly. Build it next (the leaf's last note).** Earlier text: My ruling ("the fit follows from the frame's units") was wrong: `frame <F>: 2` carries only an axis count. The mechanism is built and off. Pick how a frame says its axes share a unit: `frame <F>: 2 in <unit>` (recommended: same-unit axes fit uniformly, no other knob), a per-axis unit list, or a fit option on the view.
2. **Release 0.1.2: Ben (2026-12-08): release once v1 is complete, not before.** The guide, the declaration line, the book page and the package-hash change reach models only in a release. It pushes to bensyverson/wb and the tap: your yes.
3. **Check the two artifacts** if you have not: a card in the gallery opens its workbench; Download in the epidemic explorer saves a file (its declaration went in as `downloads: {}`, the guide teaches `true`).
4. Rulings I made this session (each in its leaf): `print pane=` reads the shown tab plus labels; hits follow paint order; a click fills its point field by type; an author's own package's hashes warn.

## Next, in order

1. Build the ruled fit (`frame <F>: <dims> in <unit>`): set `Extent::fit` in `crates/wb-ui/src/read.rs` and the web/ at-layer placement (note on `7vHb3g`).
2. Review the unreviewed range above.
3. Release 0.1.2 only when v1 is complete (Ben) (`scripts/release-wb/README.md`; the assets folder now needs `COMMIT`, written by `build-all.sh`).
4. The CDN loader (`7I6SDe`: step 1, `wb bundle --loader`; probe already answered), then `BDa5zr`.
5. Follow-ups filed this session: `cf3U7N` (Book pane `play`, `at=` scroll, and rev75a's four low findings), `vKKPf0` (rev75b's small findings), `yaOCRE` (manifest-level K004).
6. v1.2 page defects (`BI6Bzz`), then `r5jDw0` (the JS kit; its note lists the old gallery.json readers to delete).
7. Chapter 2 stage 0 can run beside these: the host draft, the C spike, the artifact probes.

## Lessons

- **I removed a running agent's worktree** after resuming it with a message: its leaf was lost and rebuilt (trap added to `project/README.md`).
- **A commit run in the background can fail the hook while the shell exits 0**: read the `commit-exit` line before closing leaves. I closed two too early once (notes corrected).
- **A new required struct field breaks every sibling branch's literals** (`Open.book`, `Extent.fit`): fix at integration, and tell running agents.
- Harness-isolated agents cannot run `job` against the main DB: the integrator claims and closes for them (trap added).

## Prerelease at wrap-up

`npm run test:prerelease` exit 1 (after 3bf9bb0b): test:kit 5,270 (5,243 pass, 27 skipped, 0 fail); prerelease JS 710 (695 pass, **15 fail**); Rust ignored tests 41 pass, 0 fail. **All 15 failures are expected**: `scripts/request-suite` and `scripts/slice-artifact`'s gallery build still read the old `gallery.json`, which c9a42b10 replaced with the trimmed Bench index; they are JS-era tools `r5jDw0` deletes (its note lists them). Until then, either delete them in a small leaf or accept the red prerelease.
