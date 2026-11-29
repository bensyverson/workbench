# The workbench trial's brief

*2026-11-29, leaf `wPQDbH`. The text each fresh agent gets, word for word, in either form, with `<DIR>` replaced by its directory. `run.sh` sets the directory up and starts the agent with this text. Adapted from the camera trial's brief (`scripts/camera-trial/brief.md`). It names no form: the leg's `docs/` holds one form's documents and the brief is the same for both.*

---

You are taking part in a test of a kit for building small domain languages and the workbenches that run them. Work only in `<DIR>`. It holds `task.md`, `rules.md`, three finished packages (`voice/`, `mixer/` and `keys/`) that you compose and do not change, the documentation under `docs/` (start at `docs/README.md`), and the tool `check.sh`.

Read `task.md` and `rules.md` first, then `docs/README.md`, then the packages and the documentation as you need them. Read long files with your file-reading tool a part at a time, by offset, not with `cat`. Don't open any file on this machine outside `<DIR>`, and don't search the web. If you find you can't go on without reading something else, stop and say so in your report instead. That is a finding, not a failure.

Your task is in `task.md`: one file, `workbench.js`, that composes the three packages into a finished workbench. Hand in what `rules.md` lists, and `REPORT.md` with the sections R7 lists, in order.

Check your work with `<DIR>/check.sh`. It prints each problem with a fix. Run it as often as you like; it logs each run.

Some of what the task needs may be something the documentation doesn't settle. Don't invent keys, options or conventions, and don't change the packages. Do what the documentation lets you, say what you guessed under **What I guessed**, and list what was missing under **Gaps**. A gap you report is a finding about the kit. A workaround hides it.

If your file-writing tool refuses to write `REPORT.md`, write it from the shell with a heredoc instead: `cat > <DIR>/REPORT.md <<'EOF'`, the report, then `EOF` on its own line.

When you are done, reply with your difficulty score and one paragraph on the hardest part.
