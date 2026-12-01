# Rules

- **R1. Your folder.** Work only in your folder. Hand in `workbench.js`, one package folder and `REPORT.md`, and nothing else. Don't open a file on this machine outside your folder, except what `check.sh` and `hash.sh` run, and don't search the web. If you can't go on without reading something else, stop and say so in REPORT.md: that is a finding, not a failure.
- **R2. The kit as documented.** Use the kit through its documentation (`docs/kit/START.md`, then `docs/kit/API.md` and the pages it points to). Don't read the kit's source, don't invent keys, options or conventions, and don't work around what it lacks. When the task needs something the kit does not give, do what the documentation allows and list the gap under **Kit gaps**. A gap you report is a finding; a workaround hides it.
- **R3. A browser tab.** The workbench runs in a browser tab with no server of its own. No network call (no `fetch`, no URL to load), no Node built-in, no dependency, no font file, no image. Everything it needs is in your files.
- **R4. First principles.** Every outline is computed by your code from the Program's arguments. The Program holds the numbers; no glyph's path data is typed into a file as the outline itself, and the stem width (and each number a handle sets) is a number literal at a builder call, under a name that contains the word `stem` for the stem width, so that it can be written back and changed.
- **R5. One Program, written out.** The face and every glyph are written in `workbench.js` as calls with literal arguments. Don't hold a handle's number in a name, a `const`, arithmetic or a call: the page writes a literal back and nothing else, and it cannot add or remove a call.
- **R6. The package.** The package folder is a Dialect package as the documentation describes: a manifest, and the files it lists with their hashes (`./hash.sh <folder>` writes them; run it after every change to the folder). Pictures are views whose module exports a `render` function (the kit runs a custom element in a browser only, and the check cannot run it).
- **R7. REPORT.md.** Write it with these sections, in this order, as headings:
  1. **What I built**: a paragraph, and where each of the task's six parts lives.
  2. **Where the documents misled me**: each place a page said or implied something that was not so, with the page.
  3. **What I had to guess**: each thing you decided without the documents saying so.
  4. **Kit gaps**: one bullet for each thing the task needs and the kit does not give, what you needed, and the smallest change that would let you say it. Or "none".
  5. **Difficulty**: 1 (easy) to 5 (very hard), and one sentence why.
- **R8. Checking.** Run `<DIR>/check.sh` as often as you like; it prints each problem with a fix, and logs each run. A violation is a G code; a kit gap (KG code) never fails the check.
