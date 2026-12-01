# The strings trial's leg prompt

*2026-12-01, leaf `78nz2P`. The text each fresh agent gets, word for word, with `<DIR>` replaced by its directory. `run.sh` sets the directory up and starts the agent with this text. Adapted from the Grotesk trial's brief (`scripts/grotesk-trial/brief.md`). The task is `task.md` in the folder: task P (a parser and evaluator) or task G (a word layout).*

---

You are taking part in a test of a kit for building small domain languages and the workbenches that run them. Work only in `<DIR>`. It holds `task.md`, `rules.md` (the rules R1 to R8), the kit's documentation under `docs/` (start at `docs/kit/START.md`, then `docs/kit/API.md`), one more page, `docs/idioms.md`, a scaffold that already runs (a package folder and `workbench.js`), and the tools `check.sh` and `hash.sh`.

Read `task.md` and `rules.md` first, then the documentation as you need it. Read long files with your file-reading tool a part at a time, by offset, not with `cat`. Don't open any file on this machine outside `<DIR>`, and don't search the web. If you find you can't go on without reading something else, stop and say so in your report instead. That is a finding, not a failure.

Your task is in `task.md`. The scaffold's package is finished except for the lambda the task names: write that lambda, and its helpers, in `workbench.js`. Hand in what `task.md` lists, and `REPORT.md` with the sections R8 lists, in order.

Check your work with `<DIR>/check.sh`. It prints each problem with a fix. Run it as often as you like; it logs each run. After you edit a file inside a package folder, run `<DIR>/hash.sh <package folder>` first.

Some of what the task needs may be something the kit doesn't have, or a page may say one thing while the kit does another. Don't work around it silently: don't invent keys, options or conventions. Do what the documentation lets you, and report what you needed, what misled you and what you guessed. A gap or a misleading page you report is a finding about the kit; a workaround hides it. The size of the workaround you needed is a finding too: say how you got around each thing.

If your file-writing tool refuses to write `REPORT.md`, write it from the shell with a heredoc instead: `cat > <DIR>/REPORT.md <<'EOF'`, the report, then `EOF` on its own line.

When you are done, reply with your difficulty score (1 easy to 5 hardest) and one paragraph on the hardest part.
