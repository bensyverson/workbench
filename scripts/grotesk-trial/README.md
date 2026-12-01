# Grotesk trial: a typeface workbench on today's kit

The harness for blind legs of rung 2 of [the pressure ladder](../../project/2026-12-01-post-slice-pressure-ladder.md): a fresh `claude -p` agent, given only the kit's documents, a task, rules and a checker, builds a **Grotesk** workbench ([Ben's sketch](../../project/2026-11-27-workbench-sketches.md)): glyphs built from stems, bowls and arches as a Grammar of builder calls; a typed word set in the font; Grips (handles) bound to builder arguments that write a literal back; the font saved as a `.glyphs` file through the kit's file action; and a metrics table or an interpolation check. The leg measures the kit, not the agent: what the leg could not say is the finding. Modeled on [scripts/lens-trial](../lens-trial/README.md) (frozen; its guards, brief shape and exit codes), with the checker built on kit/core's Core and the host's session as [scripts/slice-trial](../slice-trial/README.md) does.

**No leg has run yet.** This is the harness; the integrator runs the legs.

## Run a leg

```sh
scripts/grotesk-trial/run.sh /private/tmp/<id>-grotesk-sonnet sonnet
GROTESK_BUDGET=8 scripts/grotesk-trial/run.sh /private/tmp/<id>-grotesk-haiku haiku
GROTESK_SETUP_ONLY=1 scripts/grotesk-trial/run.sh /private/tmp/<id>-look sonnet   # lays the folder out, starts no agent
```

`<dir>` must be fresh, absolute and outside the repository and `~/.claude`. Sandbox off (`claude` reads `~/.claude`). Dogfood tiers: Sonnet, and at least one Haiku, never Opus. `run.sh` writes `transcript.jsonl`, `stderr.txt`, `log.jsonl` (one line per checker run) and `wall.txt`. For a transcript's metrics, `scripts/lens-trial/metrics.js <leg dir>` reads any such folder. To check a hand-in: `node scripts/grotesk-trial/check.js <leg dir>` (exit 0 clean, 1 violations, 2 bad invocation, 3 the checker failed, 4 the folder is missing); `GROTESK_TRIAL_LOG=<file>` appends one JSON line.

## What is here

| Path | What |
|---|---|
| `docs/task.md`, `docs/rules.md` | the task (Ben's sketch quoted whole; six parts; what the checker does) and the rules (R1 to R8; R7 is REPORT.md's five sections). They name no Control set, frame or glyph set as a floor, and hold no line of kit code (`test/setup.test.js`). `<KIT>` and `<DIR>` are filled in |
| `brief.md`, `run.sh`, `setup.js` | the brief, the launcher and the leg's folder: the task and rules, the kit's author documents laid out as in the repository (`kit/START.md`, `API.md`, `docs/*.md`, the pages API.md links, the view contract draft), `check.sh`, `hash.sh`. No fixture, glyph, plist or worked view |
| `check.js`, `checker/` | the checker. `leg.js` the order of the checks, `drive.js` what is done to the running page (markup, typing, a Grip's drag, the export), `env.js` the page in Node, `plist.js` and `glyphs.js` a plist reader and a glyph reader that do not share the leg's writer, `scan.js` text checks, `codes.js` every code |
| `fixtures/leg/` | the reference leg: a seven-glyph face (`workbench.js`, `grotesk/`, `REPORT.md`) that checks clean. Never a leg's input. Each file starts with `// @ts-nocheck`, since it imports `kit/define` by name and `tsconfig.json` is shared |
| `leg-fixture.js` | the tests' leg folders: the reference with edits applied and the package rehashed |
| `test/` | `plist.test.js`, `scan.test.js`, `check.test.js` (the reference is clean; one broken copy for each of G100 to G102, G110, G112, G113, G120, G122, G123, G130 to G135, G141, G150, G160 and the KG02 path), `setup.test.js` (the folder's contents, API.md's links, blindness, `check.sh` end to end, `run.sh`). About 2.6 s of `npm test` |

## What the checker does

It opens `workbench.js` with its one package folder through kit/core's Core and the host's own session, frames ticked by hand, then does what a person would, through the host's calls: `session.control` for the text Control, `session.viewEvent("wb-grip", …)` for a drag (a preview at the Grip's own point, a preview at the offset, a commit), kit/page's `runAction` on the declared file action. It never assumes a leg's names: the Controls, Grips, views and the action are read from the loaded UI. Every view must be a `render` view (a custom element needs a browser).

| Code | Fails when |
|---|---|
| G100 | no `workbench.js`, or not exactly one package folder |
| G101 | the workbench does not load or run (every kit error, listed) |
| G102 | a code file reaches the network or a Node built-in |
| G110, G111 | no text Control; the kit refused a record the checker typed |
| G112, G113 | no view draws a `path` with data; two different typed words give one picture |
| G120 to G125 | fewer than two Grips; a Grip not bound to an `arg.` address; a drag that wrote nothing (or more than one number), or a Grip the page disabled (its H011 beside it); a drag that moved no outline; an export that did not follow; a typed word lost across a drag although its Control writes back |
| G130 to G136 | no file action; it threw or the kit refused it (H013); not a `.glyphs` file; not a plist; fewer than six glyphs; a glyph with no closed path of three nodes; no curve node anywhere |
| G140 to G143 | no number written after a name containing `stem`; changing it left the export as it was (a hardcoded outline); changed fewer than two glyphs; thicker stems made a glyph lighter and another heavier |
| G150 | no table tile or table of at least six rows, and no interpolation check, shown |
| G160 | REPORT.md is missing or lacks a section |

**Kit gaps (KG codes) never fail a leg.** The checker lists them for every leg so the finding does not depend on the leg noticing, and prints each bullet the leg lists under "Kit gaps". Today:

- **KG01: the page never runs a declared action.** A package can declare `actions: { <name>: { gives: "file" } }`, and kit/page's `runAction` works (the checker calls it as the host would), but nothing in kit/page/host or kit/core calls it, so no person can save the font from the page. [The view contract draft](../../project/2026-11-29-view-contract-draft.md) lists "`runAction` wired at last"; it is not. `test/scan.test.js` pins this open and fails when the page starts to offer actions: delete KG01 then.
- **KG02: a typed word is reset by a Grip's write-back**, unless the text Control writes its word back to a literal (`to`). A `wb-grip` rebuild reruns `init` (the draft rules that such values are params), so a word held only in state is lost on the first drag. The checker types the word before and after a drag on fresh pages and compares the pictures; it is G125 where the Control has `to`.

## The reference leg, and what the checker leans on

A leg's choices are its own; these are the reference's, for a reader to see what a clean leg can look like. Its Grammar has a face call (`metrics`: x-height, cap height, stem, contrast, roundness), a `word` call, and a `glyph` construct with `stem`, `bowl`, `arch` and `advance` calls; its runtime computes each outline (cubic arcs from the roundness, a thin horizontal from the contrast) as path data in state; two render views (a framed specimen with a Grip on the stem and one on a rail under it, and the typed word); a text Control with `to`; a table tile; an action that writes the plist. Two things the checker cannot see: that the letters look like letters (no pixels), and that the stem Grip sits beside the stem.

## Traps

- **Two checks of the same package in one process give the second the first's UI** → kit modules are cached by text and a UI registers once per Grammar instance, so a variant whose files equal an earlier leg's gets that leg's Controls and views. `leg-fixture.js` appends a unique line to each package file; do the same in any test that opens variants of one package. (confirmed 2026-12-01)
- **A Grip drag that writes nothing** → the first `wb-grip` event of a drag is where it starts from, so a preview at the offset, or a commit alone away from the Grip's point, is a drag of zero. `checker/drive.js`'s `drag` previews at the Grip's own point first. (confirmed 2026-12-01)
- **A text Control with `to` is the part's own: its name is `<part>.<control>` and it still needs its `.wire(page.out.<control>, …)`** → the checker reads `session.forms()`, never a name; without the wire the kit warns S120. (confirmed 2026-12-01)
- **`npm run typecheck` fails on the fixtures** → each file under `fixtures/leg` starts with `// @ts-nocheck`, since `tsconfig.json` is shared and lists no exclusion for this folder; keep the line when editing, and rehash the package with `node scripts/pkg/hash.js scripts/grotesk-trial/fixtures/leg/grotesk`. (confirmed 2026-12-01)
