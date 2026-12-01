# Report: the studio's worst problem

## 1. Difficulty

**2 of 5.** The pages named every shape I needed (`defineTool`, the `diagnostics` fact, the `reveal` action, panel nodes and `send`), and the checker's output was enough to test against. What took judgment was the reading of "most serious" and of when a line is pressable, not the kit's API.

## 2. What I wrote and why

**`problems/wb-package.json`**: the manifest, as the tool section of API.md describes: `entry.tool` names `problems.tool.js`, `modules` lists the one panel file, `kit` is `"0.5"`, copied from the other packages' manifests. No `dialect`, `grammar`, `ui`, `runtime`, `examples` or `tests`, since a tool has none. `files` was filled by `./hash.sh problems`.

**`problems/problems.tool.js`**: one `defineTool("problems", …)` with `reads: ["diagnostics"]`, `acts: ["reveal"]` and one view, `worst`, a panel with the label "Problems". The export and the package share the name `problems`, which is what the workbench imports. The view is named for what it shows.

**`problems/problems.js`**: a pure `layout(snapshot, ui)` and the `previews` it must have. It is written in plain JavaScript with no imports, as the panel docs require.
- `worstOf(all)` returns `all.find(error) ?? all.find(warning) ?? all[0]`. That is the task's rule: an error beats a warning, and among equals the first one in the list wins. I used `find` on the list as handed over, so order is whatever the host gives.
- Counts are `N errors, M warnings`, built with a small `plural` helper, so "1 error" reads correctly.
- With no diagnostics, the view returns the text "Nothing is wrong." in the `good` color.
- The worst problem sits in its own box with the `shade` background, so it is set apart. Its severity, code and source are on the first line, colored `bad` for an error and `warn` otherwise. The message and the fix are `wrap: true` with no `maxLines`, so nothing is cut.
- The location is a `ui.button` with the send `{ act: "reveal", with: { file, line } }`, but only when `file` is a string and `line` is a number. That is the rule API.md gives for `send`. With a file and no line, the file name is plain dimmed text. With neither, nothing is shown there, so nothing looks pressable.
- The outer box is `scroll: true, height: "fill"`. A long message must stay readable in full, and this makes a message taller than the cell scroll instead of being cut. I explain the reason for this below.
- `previews` has five states: `nothing` (no diagnostics), `warnings` (the studio's real S120 warning, at its real line), `errorWins` (an error after a warning, to show the error wins and a button-less error with no file), `long` (a very long message, to test wrapping), and `fileNoLine` (a file but no line). Each preview's snapshot holds only `diagnostics`, the one fact read. Previews are hand-copied from the kit's output, not generated from it.

**`problems/README.md`**: a reference in the same form as the other packages' READMEs: what it reads, does and shows.

**`workbench.js`**, two additions and no other changes:
- Line 4: `import { problems } from "problems";`, after the transport import. The folder name and the import name match, as the workbench docs require.
- In the `.show` row, a third item: `{ share: 2, cell: problems.view.worst },`, after the existing `tabs` item. A tool is placed once, in a split or in tabs, and it cannot go in a stack, so a split item is the place for it. The view gets its own cell in the row, as the task asks, and the stage and the tabs keep their shares.
- Side effect: the studio's S126 diagnostics now report `workbench.js:19`, not `:18`, because my import line moves the `.part` call down one line. I did not touch the existing lines.

**`REPORT.md`**: this file.

Files I also left in the folder: `preview-warnings.png` (a render I made with `wb preview … --png` to look at the view), and `log.jsonl`, which `check.sh` creates.

## 3. Where the pages made me guess

- API.md, `reveal` row: *"the editor shows that line of the workbench file"*. I read this as the only file a `reveal` can open. But the view sends `reveal` for any diagnostic with a file and a line, because the docs only say to give no `send` when there is no `file` or no `line`. So a warning from a package file such as `loops/…` would send a `reveal` the docs do not promise to handle. I could not test that: the current studio has only workbench-file diagnostics. I guessed that the rule about missing fields was the only limit, and I did not add a check for the file name.
- API.md, `diagnostics` row: *"`line` counts from 1 in `file`"*, with no statement of what `file` is relative to. The live `--json` output gives `"file":"workbench.js"`, which looks like a path relative to the workbench folder. I assumed that is what the editor expects.
- API.md, `diagnostics` row: *"a list of …"* with no word on order. The task asks for "the first one the kit lists", and I took the order from `wb check --json`. The docs do not say that the page passes the facts to the tool in that same order.
- `wb preview` on the `long` state, which printed: *`overflow  col  311 px high, the cell has 260` / `fix: give col/col[1] scroll: true and height: "fill"; also give col height: "fill"`*. It was not clear which box `col[1]` is, and it did not say whether this overflow matters on the page. API.md, "The host sizes a view", says that *"what is taller or wider than the cell scrolls in it, with nothing to declare."* So I could not tell whether the preview's overflow was a real defect or only a preview's. I added `scroll: true, height: "fill"` to the outer box, which made the warning go away, and I guessed that this was right.
- The `kit` value in the manifest: the pages do not say what version to write. K003 is named in the package docs, but no current value is given. I copied `"0.5"` from the other packages. `check.sh` accepts it.
- The `severity` values: API.md names `"error"` and `"warning"` only. I count warnings as `severity === "warning"`, and anything else is in neither count. The rule is my own.
- The placement, `share: 2`. The pages give no guidance for how wide a tool cell should be. I chose 2 because the message needs width and the tabs cell is 1.
- Whether a `null` child is allowed in `ui.col`. The API sample shows `condition ? node : null`, and I followed it. The preview accepted it.

## 4. How I know it works

What I ran, and what each one showed:
- `./check.sh` on the untouched studio, before any change: `0 errors, 3 warnings`. The three are S126 (`orbits.out.sends.lead.note`), S126 (`orbits.out.sends.bass.note`) and S120 (`head.in.tempo`), all at line 18. The most serious problem is therefore the first warning, S126 for `lead`, and that is what the view should show.
- `./check.sh` after my changes: the studio still gives `0 errors, 3 warnings`, the tool shows as `problems 0.1.0: reads diagnostics; acts reveal` with its view `problems.view.worst`, and `wb check problems` passes with "its previews checked". The only failure left is the missing `REPORT.md`, which this file fixes.
- `wb show workbench.js` lists the tool and places it, with its view and the rest of the page.
- `wb preview problems worst`, for all five states: no overflow, clipping, squeezing or other problem, once I added the outer scroll. The `errorWins` state shows the error ahead of the warning, and the no-line state gives no button.
- The `warnings` state rendered to a PNG with `wb preview … --png` and viewed. It shows `0 errors, 1 warning`, the warning in its own shaded box with the message and fix in full, and the location as a button, `workbench.js:18` (the preview's sample line; the live value is now 19). The text is readable and nothing is cut.
- `wb check workbench.js --json`: the diagnostic records carry `file` and `line`, which the view relies on, and the S126 entries are first in the list.

What I could not see:
- The page itself. There is no browser here, so I did not see the view placed in the studio's live page, nor whether its cell scrolls as the docs say.
- The live fact feed. `wb check` does not run the tool's view with the workbench's real diagnostics, so my confidence that the page passes the same list, in the same order, rests on the docs and the JSON output, not on a run.
- The `reveal`. I cannot tell whether the editor opens at the line, nor what it does for a file other than the workbench file.
- Whether pressing the button in the live page goes through the tool's `reveal` action. The check judged the send by name and shape only.

## 5. What I wanted to write and could not

- **The worst problem as a kit fact.** I wanted the kit to give the tool the worst diagnostic already chosen by its own rules, or at least a severity order, so the choice is not written again in the tool. The tool gets a flat list, and the "error first, then first in the list" rule is my code.
- **A reveal that says which file it opens.** I wanted to press a line of a package file, as a `loops` diagnostic points to one, and for the docs to say whether a `reveal` for that file works. They say only "the workbench file".
- **Real sample data in the previews.** I wanted the previews to be the kit's own `wb check --json` output, not copies I typed out. A tool's previews are plain data in its module, so I copied the real S120 and S126 records by hand, which means they could drift from what the kit prints.
- **A fact for the live diagnostics' order.** I wanted the docs to say the page passes `diagnostics` in the order the check prints them, so "the first one the kit lists" has a single meaning. I could only assume it.
- **A way to test the live view.** I wanted to run the tool's view against the studio's real facts in a headless run, the way `wb run` plays the workbench, to see the tool's button and the counts with real data. The kit's tools check the view's samples, not the live facts.
